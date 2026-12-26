import { DesignGoalAction } from "naviwealth/native";
import { displayAmount } from "naviwealth-sdk/money";
import type { NaviExtension } from "naviwealth-sdk/types";
import {
  ActionRow,
  DesignText,
  DisclosureChevron,
  pressed,
  Reveal,
  type RowListItem,
} from "naviwealth-sdk/ui";
import { computed, signal, View } from "nsh";
import { Button } from "nsh/base";
import { dated } from "./format";
import { tr } from "./i18n";
import { Footnote, Rows } from "./ui";

type Dining = NaviExtension.ReviewDining;
type Group = NaviExtension.ReviewDiningGroup;

export function DiningStory(props: {
  dining: Dining;
  selection: NaviExtension.ReviewSelection;
  onDay: (day: string) => void;
  onReview: () => void;
}) {
  const open = signal(false);
  const model = computed(() => {
    const { current, previous, days } = props.dining;
    const money = (minor: string) => displayAmount(minor, props.selection.currency);
    const perMeal = (group: Group) => (group.mean_minor === null ? "—" : money(group.mean_minor));
    const coverage = (period: NaviExtension.ReviewDiningPeriod) =>
      tr("已关联 %{linked}/%{total} 餐 · 每餐 %{cost}", {
        linked: period.all.meals,
        total: period.logged_meals,
        cost: perMeal(period.all),
      });
    const title = tr("我的餐费 · %{cost}", { cost: money(current.all.minor) });
    const rows: RowListItem[] = [];
    if (previous.all.meals) {
      rows.push({
        title: tr("对比期餐费"),
        value: money(previous.all.minor),
        sub: coverage(previous),
      });
      rows.push({
        title: tr("关联餐数与单价"),
        value: tr("%{before} → %{now} 餐", { before: previous.all.meals, now: current.all.meals }),
        sub: tr("每餐 %{before} → %{now}", {
          before: perMeal(previous.all),
          now: perMeal(current.all),
        }),
      });
    }
    const cost = (title: string, g: Group) => {
      if (g.meals) {
        rows.push({
          title,
          value: money(g.minor),
          sub: tr("%{count} 餐 · 每餐 %{cost}", { count: g.meals, cost: perMeal(g) }),
        });
      }
    };
    cost(tr("周一至周五"), current.weekdays);
    cost(tr("周末"), current.weekends);
    cost(tr("其中：标为外卖"), current.delivery);
    const nutrition = (g: Group) =>
      tr("%{count} 餐 · 餐均 %{energy} kcal · 蛋白质 %{protein} g", {
        count: g.meals,
        energy: Math.round(g.mean_kcal ?? 0),
        protein: g.mean_protein_g?.toFixed(1),
      });
    const names = [tr("早餐"), tr("午餐"), tr("晚餐"), tr("加餐")];
    current.slots.forEach((g, i) => {
      if (g.meals) {
        rows.push({
          title: names[i],
          value: tr("每餐 %{price}", { price: perMeal(g) }),
          sub: nutrition(g),
        });
      }
    });
    const links = days.map(({ day, linked }) => ({
      id: `dining-${day}`,
      title: dated(day),
      value: money(linked.minor),
      sub: nutrition(linked),
      onPress: () => props.onDay(day),
    }));
    return { title, subtitle: coverage(current), rows, links };
  });
  const review = () => (
    <ActionRow
      id="review-dining"
      label={tr("核对餐费")}
      value={tr("%{n} 餐待关联", { n: props.dining.pending_meals })}
      run={props.onReview}
    />
  );
  return (
    <If when={props.dining.current.all.meals > 0} else={review()}>
      <Reveal
        open={open()}
        content={
          <View style={{ gap: 8, paddingBottom: 12 }}>
            <If when={props.dining.pending_meals > 0}>{review()}</If>
            <Footnote>
              {tr("按用餐日统计。原付款先按人数、再按关联餐食均分，不扣退款。未关联的餐食不计入。")}
            </Footnote>
            <DesignGoalAction metric="dining.personal_cost" currency={props.selection.currency} />
            <Rows topHairline items={model().rows} />
            <DesignText variant="headline">{tr("按日核对")}</DesignText>
            <Rows items={model().links} />
          </View>
        }
      >
        <Button
          testID="extension-action-dining"
          accessibilityState={{ expanded: open() }}
          accessibilityLabel={[model().title, model().subtitle].join(" · ")}
          activeStyle={pressed("row")}
          onPress={() => open.set(!open())}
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
          <DisclosureChevron expanded={open()} />
        </Button>
      </Reveal>
    </If>
  );
}
