import { defineContracts } from "../../sdk/contracts";

export default defineContracts([
  {
    id: "import-ccb-csv",
    type: "import",
    case: {
      file: {
        name: "ccb-sample.csv",
        text: '交易日期,交易时间,摘要,支出金额,收入金额,币种,卡号后四位,交易流水号,交易状态\n2026-11-01,09:10:00,工资,,42.13,CNY,1234,s1,成功\n2026-11-02,,"物业费, 样例",15.09,,CNY,1234,s2,成功\n2026-11-03,,冲正,0.00,,CNY,1234,s3,已撤销\n',
      },
      expected: {
        rows: [
          {
            line: 2,
            date: "2026-11-01T09:10:00",
            kind: "income",
            amount_minor: "4213",
            currency: "CNY",
            payee: "工资",
            payment_method: "建设银行储蓄卡(1234)",
            reference: "s1",
            category_hint: "salary",
          },
          {
            line: 3,
            date: "2026-11-02",
            kind: "expense",
            amount_minor: "-1509",
            currency: "CNY",
            payee: "物业费, 样例",
            payment_method: "建设银行储蓄卡(1234)",
            reference: "s2",
            category_hint: "housing",
          },
        ],
        issues: [
          {
            line: 4,
            code: "ignored-status",
          },
        ],
        candidate_count: 3,
      },
    },
  },
]);
