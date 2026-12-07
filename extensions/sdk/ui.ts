/** Classic JSX factory for the existing JSON view vocabulary. No browser or
 * component runtime is involved. Only the package's host-facing handle remains global.
 */
type View = NaviExtension.View;
export type Child = View | false | null | undefined | Child[];
type IntrinsicProps<T extends View> = Omit<T, "type" | "children"> &
  (T extends { children: View[] } ? { children?: Child } : { children?: never });
type NativeIntrinsicElements = {
  [K in View["type"]]: IntrinsicProps<Extract<View, { type: K }>>;
};
export type IntrinsicElements = NativeIntrinsicElements;

function append(children: Child[], nodes: View[]): void {
  for (const child of children) {
    if (Array.isArray(child)) {
      append(child, nodes);
    } else if (child) {
      nodes.push(child);
    }
  }
}

/** Function components receive props, with child nodes as an array when
 * supplied. Intrinsics have exactly the same props as their JSON node. */
export function h<P extends object>(
  tag: keyof IntrinsicElements | ((props: P) => View),
  attributes: P | null,
  ...children: Child[]
): View {
  const { children: supplied, ...props } = (attributes ?? {}) as P & { children?: Child };
  const nodes: View[] = [];
  append(children.length ? children : [supplied], nodes);
  if (typeof tag === "function") {
    return tag({
      ...props,
      ...(children.length || supplied !== undefined ? { children: nodes } : {}),
    } as P);
  }
  if (
    ["card", "stack", "page", "row", "section", "surface", "timeline", "timeline-day"].includes(tag)
  ) {
    return { ...props, type: tag, children: nodes } as View;
  }
  if (nodes.length) {
    throw new Error("This view node does not accept children");
  }
  // JSX checks the discriminated intrinsic props before this transform.
  return { ...props, type: tag } as unknown as View;
}

declare global {
  namespace JSX {
    type Element = NaviExtension.View;
    interface ElementChildrenAttribute {
      children: unknown;
    }
    type IntrinsicElements = NativeIntrinsicElements;
  }
}
