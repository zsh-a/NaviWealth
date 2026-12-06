import { minorParts } from "../../sdk/format";

export type BudgetForm = { allowed: boolean; yuan: number | null };

function currency(minor: string): string {
  const { sign, decimal } = minorParts(minor);
  return `${sign}¥${decimal}`;
}

function overview(data: NaviExtension.SpendingSummary): NaviExtension.View {
  return {
    type: "card",
    title: "人民币净支出",
    children: [
      { type: "metric", value: currency(data.total_minor), caption: `${data.from} — ${data.to}` },
      { type: "text", text: "已确认的人民币支出，包含退款。" },
    ],
  };
}

function breakdown(data: NaviExtension.SpendingSummary): NaviExtension.View {
  const children: NaviExtension.View[] =
    data.categories.length === 0
      ? [{ type: "text", text: "这段时间没有人民币支出记录。" }]
      : [
          {
            type: "list",
            items: data.categories.slice(0, 10).map(({ name, minor }) => ({
              title: name,
              value: currency(minor),
            })),
          },
        ];
  if (data.category_count > 10) {
    children.push({
      type: "text",
      text: `仅显示 ${data.category_count} 个分类中金额排序前 10 项，净支出合计涵盖所有分类。`,
    });
  }
  return { type: "card", title: "支出分类", children };
}

function budget({ allowed, yuan }: BudgetForm): NaviExtension.View {
  let children: NaviExtension.View[];
  if (!allowed) {
    children = [
      {
        type: "text",
        text: "允许此扩展提出预算草稿后，可在这里设置拟议金额；权限可在扩展详情中更改。",
      },
    ];
  } else if (yuan === null) {
    children = [{ type: "text", text: "保存的拟议金额无效，请检查扩展数据。" }];
  } else {
    children = [
      {
        type: "control",
        control: {
          key: "budget-yuan",
          binding: "state",
          label: "拟设月预算",
          value: yuan,
          spec: { type: "stepper", min: 100, max: 100000, step: 100, unit: "元" },
        },
      },
      { type: "button", label: "预览月预算草稿", action: "propose-budget" },
      { type: "text", text: "拟议金额并非当前预算，只有在宿主草稿中确认后才会生效。" },
    ];
  }
  return { type: "card", title: "预算", children };
}

function financeAccess(): NaviExtension.View {
  return { type: "text", text: "允许读取财务数据后，即可查看已确认账本的消费统计。" };
}

export function SpendingDenied(form: BudgetForm): NaviExtension.View {
  return { type: "stack", children: [financeAccess(), budget(form)] };
}

export function SpendingPage(
  data: NaviExtension.SpendingSummary,
  form: BudgetForm,
): NaviExtension.View {
  return {
    type: "stack",
    children: [
      overview(data),
      { type: "button", label: "本月至今", action: "month" },
      { type: "button", label: "近 7 天", action: "week" },
      breakdown(data),
      budget(form),
    ],
  };
}
