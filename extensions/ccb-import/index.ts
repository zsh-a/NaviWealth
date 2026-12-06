function handle(request: NaviExtension.Invocation): NaviExtension.InvocationResult {
  // Representative CCB savings-account CSV reader. Only reads the picked text.
  function csv(line: string): string[] | null {
    const cells = [];
    let cell = "",
      state = "start";
    for (let i = 0; i < line.length; i++) {
      const ch = line[i];
      if (state === "quoted") {
        if (ch === '"') {
          if (line[i + 1] === '"') {
            cell += '"';
            i++;
          } else state = "after";
        } else cell += ch;
      } else if (ch === ",") {
        cells.push(cell);
        cell = "";
        state = "start";
      } else if (state === "after") return null;
      else if (ch === '"') {
        if (state !== "start") return null;
        state = "quoted";
      } else {
        cell += ch;
        state = "plain";
      }
    }
    if (state === "quoted") return null;
    cells.push(cell);
    return cells.map((s) => s.trim());
  }
  function cents(value: string): bigint | null {
    if (!value) return 0n;
    if (!/^(?:\d+|\d{1,3}(?:,\d{3})+)(?:\.\d{1,2})?$/.test(value)) return null;
    const [whole, fraction = ""] = value.replace(/,/g, "").split(".");
    if (whole.length > 17) return null;
    const exact = BigInt(whole) * 100n + BigInt(fraction.padEnd(2, "0"));
    return exact <= 9223372036854775807n ? exact : null;
  }
  function validDate(day: string, time: string): boolean {
    if (!/^\d{4}-\d{2}-\d{2}$/.test(day)) return false;
    const [y, m, d] = day.split("-").map(Number);
    const leap = y % 4 === 0 && (y % 100 !== 0 || y % 400 === 0);
    const limits = [31, leap ? 29 : 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
    return (
      m >= 1 &&
      m <= 12 &&
      d >= 1 &&
      d <= limits[m - 1] &&
      (!time || /^(?:[01]\d|2[0-3]):[0-5]\d:[0-5]\d$/.test(time))
    );
  }
  function parseStatement(
    file: NaviExtension.ImportFile,
  ): NaviExtension.ImportReport {
    const lines = file.text.split(/\r?\n/);
    const header = csv(lines[0]);
    const expected = [
      "交易日期",
      "交易时间",
      "摘要",
      "支出金额",
      "收入金额",
      "币种",
      "卡号后四位",
      "交易流水号",
      "交易状态",
    ];
    if (!header || header.join("|") !== expected.join("|"))
      throw new Error("Unsupported CSV columns");
    const rows: NaviExtension.ImportRow[] = [],
      issues: NaviExtension.ImportReport["issues"] = [];
    for (let i = 1; i < lines.length; i++) {
      if (!lines[i].trim()) continue;
      const line = i + 1,
        issue = (code: NaviExtension.IssueCode) => issues.push({ line, code });
      const fields = csv(lines[i]);
      if (!fields || fields.length !== expected.length) {
        issue("malformed-row");
        continue;
      }
      const [
        day,
        time,
        payee,
        withdrawal,
        deposit,
        currency,
        last4,
        reference,
        status,
      ] = fields;
      if (!validDate(day, time)) {
        issue("invalid-date");
        continue;
      }
      if (["已撤销", "失败", "取消"].includes(status)) {
        issue("ignored-status");
        continue;
      }
      if (
        status !== "成功" ||
        !payee ||
        payee.length > 256 ||
        !/^\d{4}$/.test(last4) ||
        !["CNY", "HKD", "USD"].includes(currency) ||
        reference.length > 256
      ) {
        issue("malformed-row");
        continue;
      }
      const out = cents(withdrawal),
        incoming = cents(deposit);
      if (out === null || incoming === null || (out && incoming)) {
        issue("invalid-amount");
        continue;
      }
      if (!out && !incoming) {
        issue("zero-amount");
        continue;
      }
      const amount = incoming - out;
      const kind = /冲正/.test(payee)
        ? "needs-direction"
        : /转账|还款|提现|充值/.test(payee)
          ? amount > 0n
            ? "transfer-in"
            : "transfer-out"
          : /退款/.test(payee)
            ? amount > 0n
              ? "refund"
              : "needs-direction"
            : amount > 0n
              ? "income"
              : "expense";
      const row: NaviExtension.ImportRow = {
        line,
        date: time ? `${day}T${time}` : day,
        kind,
        amount_minor: amount.toString(),
        currency,
        payee,
        payment_method: `建设银行储蓄卡(${last4})`,
      };
      if (reference) row.reference = reference;
      if (kind === "income" && /工资/.test(payee)) row.category_hint = "salary";
      if (kind === "expense" && /物业/.test(payee)) row.category_hint = "housing";
      if (kind === "expense" && /水电|燃气/.test(payee))
        row.category_hint = "utilities";
      if (kind === "expense" && /加油|交通/.test(payee))
        row.category_hint = "transport";
      rows.push(row);
    }
    return { rows, issues, candidate_count: rows.length + issues.length };
  }

  switch (request.type) {
    case "statement-import": return parseStatement(request.file);
  }
  throw new Error("Unsupported invocation");
}
