import { displayAmount } from "naviwealth-sdk/assets/money";
import type { NaviExtension } from "naviwealth-sdk/types";
import {
  DesignText,
  DisclosureChevron,
  pressed,
  Reveal,
  type RowListItem,
} from "naviwealth-sdk/ui";
import { computed, signal, View } from "nsh";
import { Button } from "nsh/base";
import { tr } from "./i18n";
import { Rows } from "./ui";

type Mix = NaviExtension.ReviewMix;

function gross(m: Mix) {
  return BigInt(m.routine_minor) + BigInt(m.fixed_minor) + BigInt(m.one_off_minor);
}
function net(m: Mix) {
  return gross(m) - BigInt(m.refunds_minor);
}

function story(
  finance: NaviExtension.ReviewFinance,
  selection: NaviExtension.ReviewSelection,
  days: number,
  records: (category: string) => void,
) {
  const { current, previous, leading, new_merchants, new_merchant_minor } = finance.drivers;
  const comparable = finance.spending.previous_records > 0;
  const money = (n: bigint, signed = false) =>
    displayAmount(n.toString(), selection.currency, signed);
  const change = net(current) - net(previous);
  const versus =
    selection.back === 0
      ? selection.period === "week"
        ? tr("较上周同期")
        : tr("较上月同期")
      : selection.period === "week"
        ? tr("较前一周")
        : tr("较前一月");
  const title = !comparable
    ? tr("支出构成")
    : change === 0n
      ? tr("支出%{period}持平", { period: versus })
      : change > 0n
        ? tr("支出%{period}多 %{amount}", { period: versus, amount: money(change) })
        : tr("支出%{period}少 %{amount}", { period: versus, amount: money(-change) });
  const average = (m: Mix) => {
    const n = BigInt(m.purchases);
    return n ? money((gross(m) + n / 2n) / n) : "—";
  };
  const ticket = (m: Mix) =>
    tr("%{count} 笔 · 笔均 %{amount}", { count: m.purchases, amount: average(m) });
  // Keep the collapsed line useful without asking the reader to compare two rows.
  const pattern = () => {
    if (!current.purchases) {
      return BigInt(current.refunds_minor) ? tr("本期只有退款") : tr("本期无付款");
    }
    if (!previous.purchases) {
      return ticket(current);
    }
    if (gross(current) === gross(previous) && change !== 0n) {
      return tr("付款总额不变，退款 %{before} → %{now}", {
        before: money(BigInt(previous.refunds_minor)),
        now: money(BigInt(current.refunds_minor)),
      });
    }
    const frequency =
      current.purchases === previous.purchases
        ? tr("同为 %{n} 笔", { n: current.purchases })
        : tr("%{before} → %{now} 笔", { before: previous.purchases, now: current.purchases });
    return tr("%{frequency} · 笔均 %{before} → %{now}", {
      frequency,
      before: average(previous),
      now: average(current),
    });
  };
  const subtitle = [pattern(), days ? tr("饮食已记 %{days} 天", { days }) : ""]
    .filter(Boolean)
    .join(" · ");
  const rows: RowListItem[] = [];
  const link = (id: string, label: string, category: string, a: Mix, b: Mix) => {
    const sub = comparable ? tr("上期 %{data}", { data: ticket(b) }) : tr("上期无支出记录");
    const value = ticket(a);
    rows.push({
      id,
      title: label,
      sub,
      value,
      accessibilityLabel: [label, value, sub].join(" · "),
      onPress: () => records(category),
    });
  };
  link("story-records", tr("全部付款"), "", current, previous);
  const breakdown = (
    label: string,
    key: "routine_minor" | "fixed_minor" | "one_off_minor" | "refunds_minor",
  ) => {
    const sign = key === "refunds_minor" ? -1n : 1n;
    const now = BigInt(current[key]) * sign;
    const before = BigInt(previous[key]) * sign;
    if (!now && !before) {
      return;
    }
    rows.push({
      title: label,
      value: money(now),
      sub: comparable ? tr("较上期 %{delta}", { delta: money(now - before, true) }) : undefined,
    });
  };
  breakdown(tr("日常"), "routine_minor");
  breakdown(tr("固定支出"), "fixed_minor");
  breakdown(tr("一次性"), "one_off_minor");
  breakdown(tr("退款抵扣"), "refunds_minor");
  if (comparable && new_merchants) {
    rows.push({
      title: tr("上期未出现的商户"),
      value: money(BigInt(new_merchant_minor)),
      sub: tr("%{n} 家 · 已含在付款中", { n: new_merchants }),
    });
  }
  if (leading) {
    link(
      "story-category",
      tr("%{name} %{delta}", {
        name: leading.name,
        delta: money(net(leading.current) - net(leading.previous), true),
      }),
      leading.account,
      leading.current,
      leading.previous,
    );
  }
  return { title, subtitle, rows };
}

export function SpendingStory(props: {
  finance: NaviExtension.ReviewFinance;
  selection: NaviExtension.ReviewSelection;
  days: number;
  records: (category: string) => void;
}) {
  const expanded = signal(false);
  const model = computed(() => story(props.finance, props.selection, props.days, props.records));
  return (
    <Reveal open={expanded()} content={<Rows topHairline items={model().rows} />}>
      <Button
        testID="extension-action-explain-spending"
        accessibilityState={{ expanded: expanded() }}
        accessibilityLabel={[model().title, model().subtitle].join(" · ")}
        activeStyle={pressed("row")}
        onPress={() => expanded.set(!expanded())}
        style={{
          minHeight: 56,
          flexDirection: "row",
          alignItems: "center",
          gap: 10,
          paddingVertical: 8,
        }}
      >
        <View style={{ flex: 1, gap: 4 }}>
          <DesignText variant="body">{model().title}</DesignText>
          <DesignText variant="caption" tone="muted">
            {model().subtitle}
          </DesignText>
        </View>
        <DisclosureChevron expanded={expanded()} />
      </Button>
    </Reveal>
  );
}
