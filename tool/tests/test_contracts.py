"""Compare the Rust wire types with their hand-written TypeScript declarations.

Types with the same name must have the same fields and values. Following what
each side sends then compares nested types, whatever they are called: a
declaration may not promise more than the host sends, or let an extension send
what the host refuses. Query results must also describe which fields the
host always sends, including fields whose value may be null.
"""
from pathlib import Path
import re
import unittest


ROOT = Path(__file__).resolve().parents[2]
RUST = ROOT / "crates/navi-extensions/src"
SDK = ROOT / "extensions/sdk/contracts"
# TypeScript name -> Rust name, where they differ.
SENT_BY_EXTENSIONS = {name: name for name in (
    "CashPublication", "Command", "EnrichmentOutput", "ForegroundSuggestion", "HookOutput", "ImportReport",
    "IntegrationPatch", "IntegrationRequest", "Manifest", "Query", "ToolOutput",
)} | {"ForegroundEventOutput": "ForegroundOutput", "PublicSearchInput": "SourceInput"}
SENT_BY_HOST = {name: name for name in (
    "EnrichmentInput", "ForegroundEvent", "HookInput", "ImportFile", "Inputs", "IntegrationResponse",
    "IntegrationTaskInput", "IntegrationTaskResult",
)} | {"PickedTextFile": "TextFile", "PublicSearchResult": "SourceResult"}
# Query variants normally return <Variant>Result or the identically named type.
QUERY_TYPES = {"ReviewReading": "ReviewReadingDetail", "Record": "RecordRow"}
# Optional on the shared Rust type, but checked before the host sends it.
ALWAYS_SENT = {"HookInput.rows[].account", "HookInput.rows[].id"}
NUMBERS = {f"{sign}{bits}" for sign in "iu" for bits in (8, 16, 32, 64, "size")} | {"f32", "f64"}
ANY, NUMBER, NULL = ("any",), ("number",), ("null",)


class Tokens:
    def __init__(self, text, pattern):
        self.items = re.findall(pattern, text)
        self.at = 0

    def peek(self, ahead=0):
        index = self.at + ahead
        return self.items[index] if index < len(self.items) else ""

    def next(self, expected=None):
        token = self.peek()
        if expected and token != expected:
            raise SyntaxError(f"expected {expected!r}, found {' '.join(self.items[self.at:self.at + 8])!r}")
        self.at += 1
        return token

    def take(self, token):
        found = self.peek() == token
        self.at += found
        return found

    def until(self, close, item):
        items = []
        while not self.take(close):
            items.append(item())
            self.take(",") or self.take(";")
        return items


class TypeScript:
    """Exported types as sets of alternatives; objects keep their fields."""

    def __init__(self, text):
        text = re.sub(r"/\*.*?\*/|//[^\n]*", "", text, flags=re.S)
        self.t = Tokens(text, r'"[^"]*"|\w+|[^\s\w]')
        self.types = {}
        while self.t.peek():
            if self.t.next() != "export" or self.t.peek() not in ("type", "interface"):
                continue
            kind, name = self.t.next(), self.t.next()
            if not name.isidentifier():
                continue
            params = self.t.until(">", self.t.next) if self.t.take("<") else []
            if kind == "type":
                self.t.next("=")
                body = self.union()
            else:
                base = self.union() if self.t.take("extends") else None
                body = self.union()
                body = ("and", [base, body]) if base else body
            self.types[name] = (params, body)

    def union(self):
        self.t.take("|")
        parts = [self.intersection()]
        while self.t.take("|"):
            parts.append(self.intersection())
        return ("or", parts) if len(parts) > 1 else parts[0]

    def intersection(self):
        parts = [self.postfix()]
        while self.t.take("&"):
            parts.append(self.postfix())
        return ("and", parts) if len(parts) > 1 else parts[0]

    def postfix(self):
        self.t.take("readonly")
        node = self.primary()
        while self.t.take("["):
            node = ("array", node) if self.t.take("]") else ("member", node, self.t.next())
            if node[0] == "member":
                self.t.next("]")
        return node

    def primary(self):
        token = self.t.next()
        if token == "(":
            node = self.union()
            self.t.next(")")
            return node
        if token == "{":
            return ("object", dict(self.t.until("}", self.field)))
        if token == "[":
            return ("tuple", self.t.until("]", self.union))
        if token == "keyof":
            return ("keyof", self.postfix())
        if token[0] == '"' or token.isdigit():
            return ("literal", token.strip('"')) if token[0] == '"' else NUMBER
        return ("name", token, self.t.until(">", self.union) if self.t.take("<") else [])

    def field(self):
        self.t.take("readonly")
        if self.t.take("["):
            self.t.until("]", self.t.next)
            key = "[]"
        else:
            key = self.t.next().strip('"')
        optional = self.t.take("?")
        self.t.next(":")
        return key, (optional, self.union())

    def shape(self, node, scope=None):
        """Every alternative of a type, with aliases and generics resolved."""
        scope = scope or {}
        kind = node[0]
        if kind == "or":
            return [option for part in node[1] for option in self.shape(part, scope)]
        if kind == "and":
            options = [{}]
            for part in node[1]:
                options = [{**left, **right[1]} for left in options for right in self.shape(part, scope)]
            return [("object", fields) for fields in options]
        if kind == "object":
            return [("object", {key: (optional, value, scope) if len(field) == 2 else field
                                for key, field in node[1].items()
                                for optional, value in [field[:2]]})]
        if kind == "array":
            return [("array", node[1], scope)]
        if kind == "tuple":
            return [("tuple", node[1], scope)]
        if kind == "keyof":
            return [("literal", key) for _, fields in self.shape(node[1], scope) for key in fields]
        if kind == "member":
            return [option for _, fields in self.shape(node[1], scope)
                    for _, value, inner in [fields[node[2].strip('"')]] for option in self.shape(value, inner)]
        if kind != "name":
            return [node]
        _, name, args = node
        if name in scope:
            return self.shape(*scope[name])
        if name in ("string", "number", "boolean", "null"):
            return [(name,)]
        if name == "never":
            return []
        if name in ("Json", "unknown"):
            return [ANY]
        if name == "Readonly":
            return self.shape(args[0], scope)
        if name == "Required":
            return [("object", {key: (False, value, inner) for key, (_, value, inner) in fields.items()})
                    for _, fields in self.shape(args[0], scope)]
        if name == "Record":
            keys = self.shape(args[0], scope)
            if all(key[0] == "literal" for key in keys):
                return [("object", {key: (False, args[1], scope) for _, key in keys})]
            return [("map", args[1], scope)]
        if name in ("Omit", "Exclude"):
            drop = {value for _, value in self.shape(args[1], scope)}
            options = self.shape(args[0], scope)
            if name == "Exclude":
                return [option for option in options if option[1] not in drop]
            return [("object", {k: v for k, v in fields.items() if k not in drop}) for _, fields in options]
        if name == "Extract":
            (_, wanted), = self.shape(args[1], scope)
            return [option for option in self.shape(args[0], scope)
                    if all(self.shape(node, inner) == self.shape(*option[1][key][1:])
                           for key, (_, node, inner) in wanted.items())]
        params, body = self.types[name]
        return self.shape(body, {p: (a, scope) for p, a in zip(params, args)})


class Rust:
    """Public serde structs and enums."""

    def __init__(self, sources):
        self.types = {}
        for text in sources:
            text = re.sub(r"//[^\n]*", "", text.partition("#[cfg(test)]\nmod ")[0])
            for match in re.finditer(r"((?:#\[(?:[^\[\]]|\[[^\]]*\])*\]\s*)*)(?:pub )?(struct|enum) (\w+)(?:<(\w+)>)? \{", text):
                attributes, kind, name, param = match.groups()
                if "Serialize" in attributes or "Deserialize" in attributes:
                    self.t = Tokens(text[match.end():], r'"[^"]*"|\w+|::|[^\s\w]')
                    members = self.t.until("}", self.field if kind == "struct" else self.variant)
                    if name in self.types:
                        raise ValueError(f"two Rust wire types are named {name}")
                    self.types[name] = (kind, self.serde(attributes), members, param)

    @staticmethod
    def serde(text):
        text = " ".join(re.findall(r"serde\s*\(([^\]]*)\)", text))
        return {**{word: True for word in re.findall(r"\w+", text)}, **dict(re.findall(r'(\w+)\s*=\s*"([^"]*)"', text))}

    def attributes(self):
        text = ""
        while self.t.take("#"):
            self.t.next("[")
            depth = 1
            while depth:
                token = self.t.next()
                depth += (token == "[") - (token == "]")
                text += token if depth else "]"
        return self.serde(text)

    def field(self):
        serde = self.attributes()
        if self.t.take("pub") and self.t.take("("):
            self.t.until(")", self.t.next)
        name = self.t.next()
        self.t.next(":")
        return serde.get("rename", name), serde, self.type()

    def variant(self):
        serde, name = self.attributes(), self.t.next()
        fields = self.t.until("}", self.field) if self.t.take("{") else None
        inner = self.t.until(")", self.type)[0] if self.t.take("(") else None
        return name, serde, fields, inner

    def type(self):
        if self.t.take("["):
            item = self.type()
            self.t.until("]", self.t.next)
            return ("Vec", [item])
        if self.t.take("("):
            return ("tuple", self.t.until(")", self.type))
        name = self.t.next()
        while self.t.take("::"):
            name = self.t.next()
        return name, self.t.until(">", self.type) if self.t.take("<") else []


class Comparison:
    def __init__(self, rust, script):
        self.rust, self.script = rust, script
        self.problems, self.active = [], set()
        self.sender = None  # None compares one type's own fields and values.

    def report(self, path, text):
        problem = f"{path}: {text}"
        if problem not in self.problems and path not in ALWAYS_SENT:
            self.problems.append(problem)

    def named(self, script, rust, sender=None):
        self.sender = sender
        if rust not in self.rust.types or script not in self.script.types:
            return self.report(script, f"no matching Rust type {rust} or TypeScript type")
        self.types((rust, []), self.script.shape(("name", script, [])), script)

    def nullable(self, rust, options, path, scope, omitted=False):
        """Compare one position's null, then its type. Host fields may be omitted instead."""
        null, options = NULL in options, [option for option in options if option != NULL]
        if rust[0] == "Option":
            if not null and not omitted and self.sender == "host":
                self.report(path, "the host may send null, TypeScript does not allow it")
            rust = rust[1][0]
        elif null and rust[0] != "Value" and self.sender == "extension":
            self.report(path, "TypeScript allows null, Rust refuses it")
        if options and self.sender:
            self.types(rust, options, path, scope)

    def types(self, rust, options, path, scope=None):
        name, args = rust
        if name in (scope or {}):
            return self.types(scope[name], options, path)
        if name == "Box":
            return self.types(args[0], options, path, scope)
        kinds = {option[0] for option in options}
        if name == "Value" or "any" in kinds:
            return
        declared = self.rust.types.get(name)
        expected = {"Vec": "array", "BTreeSet": "array", "BTreeMap": "map", "Map": "map", "tuple": "tuple",
                    "String": "string", "bool": "boolean", **dict.fromkeys(NUMBERS, "number")}.get(name)
        if expected and kinds != {expected} and not (expected == "string" and kinds <= {"literal", "string"}):
            return self.report(path, f"Rust {expected}, TypeScript {sorted(kinds)}")
        if expected in ("array", "map"):
            for _, item, inner in options:
                self.nullable(args[-1], self.script.shape(item, inner), f"{path}[]", scope)
        if expected == "tuple":
            for _, items, inner in options:
                if len(items) != len(args):
                    self.report(path, f"Rust has {len(args)} items, TypeScript {len(items)}")
                for index, (part, item) in enumerate(zip(args, items)):
                    self.nullable(part, self.script.shape(item, inner), f"{path}[{index}]", scope)
        if expected:
            return
        kind, serde, members, param = declared
        # A recursive type is compared once for each way it is declared.
        key = (self.sender, name, str(args), str([option[:2] for option in options]))
        if key in self.active:
            return
        self.active.add(key)
        scope = {param: args[0]} if param else {}
        if kind == "struct":
            self.fields(members, options, path, scope)
        elif "untagged" in serde:
            for _, _, _, inner in members:
                self.types(inner, [o for o in options if o[0] == {"String": "string", "bool": "boolean"}.get(
                    inner[0], "number")], path, scope)
        else:
            self.enum(serde, members, options, path, scope)

    def fields(self, members, options, path, scope, tag=()):
        if any(option[0] != "object" for option in options):
            return self.report(path, f"Rust object, TypeScript {sorted({option[0] for option in options})}")
        shapes = [fields for _, fields in options]
        extra = {key for fields in shapes for key in fields} - {name for name, _, _ in members} - set(tag)
        for name in sorted(extra):
            self.report(f"{path}.{name}", "only in TypeScript")
        for name, serde, rust in members:
            place = f"{path}.{name}"
            found = [fields[name] for fields in shapes if name in fields]
            if not found:
                self.report(place, "only in Rust")
                continue
            absent = len(found) < len(shapes) or any(optional for optional, _, _ in found)
            omitted = "skip_serializing_if" in serde
            accepted = "default" in serde or (rust[0] == "Option" and "deserialize_with" not in serde)
            if self.sender == "extension" and absent and not accepted:
                self.report(place, "optional in TypeScript, required by Rust")
            if self.sender == "host" and omitted and not absent:
                self.report(place, "the host may omit it, TypeScript always expects it")
            if self.sender == "host" and absent and not omitted:
                self.report(place, "optional in TypeScript, always sent by the host")
            values = [value for _, node, inner in found for value in self.script.shape(node, inner)]
            self.nullable(rust, values, place, scope, omitted)

    def enum(self, serde, members, options, path, scope):
        style, tag, content = serde.get("rename_all"), serde.get("tag"), serde.get("content")
        variants = {own.get("rename", self.wire(name, style)): (fields, inner) for name, own, fields, inner in members}
        if tag is None:
            return self.values(set(variants), {o[1] if o[0] == "literal" else o[0] for o in options}, path)
        cases = {}
        for option in options:
            if option[0] != "object" or tag not in option[1]:
                return self.report(path, f"TypeScript has no {tag!r} tag")
            _, node, inner = option[1][tag]
            for _, value in self.script.shape(node, inner):
                cases.setdefault(value, []).append(option)
        self.values(set(variants), set(cases), path)
        for value in sorted(variants.keys() & cases.keys()):
            fields, inner = variants[value]
            if inner and content:
                fields = [(content, {}, inner)]
            elif inner:
                fields = self.rust.types[inner[0]][2]
            self.fields(fields or [], cases[value], f"{path}<{value}>", scope, (tag,))

    def values(self, rust, script, path):
        # An extension may be offered fewer choices than the host accepts.
        if rust - script and self.sender != "extension":
            self.report(path, f"only in Rust: {', '.join(sorted(rust - script))}")
        if script - rust:
            self.report(path, f"only in TypeScript: {', '.join(sorted(script - rust))}")

    @staticmethod
    def wire(name, style):
        if style == "UPPERCASE":
            return name.upper()
        separator = {"kebab-case": "-", "snake_case": "_"}.get(style)
        return re.sub(r"(?<!^)(?=[A-Z])", separator, name).lower() if separator else name


def compare(rust_sources, script_source, sent_by_extensions=(), sent_by_host=()):
    rust, script = Rust(rust_sources), TypeScript(script_source)
    comparison = Comparison(rust, script)
    for name in sorted(rust.types.keys() & script.types.keys()):
        if not script.types[name][0]:  # Generics are compared where they are used.
            comparison.named(name, name)
    for sender, pairs in (("extension", sent_by_extensions), ("host", sent_by_host)):
        for name in pairs:
            comparison.named(name, pairs[name], sender)
    if "Query" in sent_by_extensions:
        comparison.sender = "host"
        (_, declared), = script.shape(("name", "QueryResults", []))
        _, serde, variants, _ = rust.types["Query"]
        kinds = {own.get("rename", comparison.wire(kind, serde.get("rename_all"))): kind
                 for kind, own, _, _ in variants}
        for unknown in sorted(declared.keys() - kinds.keys()):
            comparison.report(f"QueryResults.{unknown}", "no matching Rust query")
        for name, kind in kinds.items():
            result = QUERY_TYPES.get(kind, f"{kind}Result" if f"{kind}Result" in rust.types else kind)
            path = f"QueryResults.{name}"
            if name not in declared:
                comparison.report(path, "missing TypeScript result")
            elif result not in rust.types:
                comparison.report(path, f"no Rust result type {result}")
            else:
                _, node, scope = declared[name]
                comparison.types((result, []), script.shape(node, scope), path)
    return comparison.problems


class ContractTests(unittest.TestCase):
    def test_typescript_matches_the_rust_wire_types(self):
        problems = compare([path.read_text() for path in sorted(RUST.rglob("*.rs"))],
                           "\n".join(path.read_text() for path in sorted(SDK.glob("*.d.ts"))),
                           SENT_BY_EXTENSIONS, SENT_BY_HOST)
        self.assertEqual(problems, [], "\n" + "\n".join(problems))

    def test_every_query_has_one_current_result(self):
        rust = [
            '#[derive(Serialize, Deserialize)]\n#[serde(tag = "type", rename_all = "kebab-case")]\n'
            'pub enum Query { ReadDay {} }',
            '#[derive(Serialize, Deserialize)]\npub struct ReadDayResult { pub total: u32 }',
        ]
        def results(fields):
            script = 'export type Query = { type: "read-day" }; export type QueryResults = {' + fields + '};'
            return set(compare(rust, script, {"Query": "Query"}))

        self.assertEqual(results('"read-day": { total: number }'), set())
        self.assertEqual(results('"other": { total: number }'), {
            "QueryResults.read-day: missing TypeScript result",
            "QueryResults.other: no matching Rust query",
        })
        self.assertEqual(results('"read-day": { total?: number }'), {
            "QueryResults.read-day.total: optional in TypeScript, always sent by the host",
        })

    def test_differences_are_reported_with_their_path(self):
        serde = "#[derive(Serialize, Deserialize)]\n#[serde(%s)]\npub "
        rust = [
            serde % "deny_unknown_fields" + """struct Row {
                pub id: String,
                #[serde(default, skip_serializing_if = "Option::is_none")]
                pub note: Option<String>,
                #[serde(deserialize_with = "required_nullable")]
                pub day: Option<String>,
                pub kind: Kind,
                pub extra: u8,
            }""",
            serde % 'rename_all = "kebab-case"' + "enum Kind { OneOff, Fixed }",
            serde % 'tag = "type", rename_all = "kebab-case"' + "enum Ask { ShowRow { row: Row }, Close }",
        ]
        script = """
            export type Kind = "one-off" | "fixed";
            export type Row = { id: string; note?: string; day: string | null; extra: number; kind: Kind };
            export type Ask = { type: "show-row"; row: Row } | { type: "close" };
        """
        ask, row = {"Ask": "Ask"}, {"Row": "Row"}
        self.assertEqual(compare(rust, script, ask, row), [])
        for before, after, expected in (
            ("extra: number; ", "", {"Row.extra: only in Rust", "Ask<show-row>.row.extra: only in Rust"}),
            ("extra: number", "extra: number; more?: string",
             {"Row.more: only in TypeScript", "Ask<show-row>.row.more: only in TypeScript"}),
            ('| "fixed"', "", {"Kind: only in Rust: fixed", "Row.kind: only in Rust: fixed"}),
            ('| { type: "close" }', "", {"Ask: only in Rust: close"}),
            ("extra: number", "extra: string", {"Row.extra: Rust number, TypeScript ['string']",
                                                "Ask<show-row>.row.extra: Rust number, TypeScript ['string']"}),
            ("day: string | null", "day: string", {"Row.day: the host may send null, TypeScript does not allow it"}),
            ("note?: string", "note: string", {"Row.note: the host may omit it, TypeScript always expects it"}),
            ("id: string", "id?: string", {"Ask<show-row>.row.id: optional in TypeScript, required by Rust",
                                           "Row.id: optional in TypeScript, always sent by the host"}),
            ("id: string", "id: string | null", {"Ask<show-row>.row.id: TypeScript allows null, Rust refuses it"}),
        ):
            with self.subTest(change=after or f"without {before}"):
                self.assertIn(before, script)
                self.assertEqual(set(compare(rust, script.replace(before, after, 1), ask, row)), expected)


if __name__ == "__main__":
    unittest.main()
