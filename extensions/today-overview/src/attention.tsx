import { DesignToday } from "naviwealth/native";
import { receiptInstruction } from "naviwealth-sdk/journal";
import {
  ActionRow,
  DesignIcon,
  DesignText,
  DisclosureChevron,
  glassStyle,
  palette,
  pressed,
} from "naviwealth-sdk/ui";
import { computed, signal, View } from "nsh";
import { Button } from "nsh/base";
import type { Summary, TodayActions } from "./format";
import { tr } from "./i18n";

type Pending = Pick<
  Summary,
  | "pending_count"
  | "pending_names"
  | "receipt_count"
  | "receipt_action"
  | "statement_pending"
  | "review_ready"
>;

/** Unfinished work, most urgent first. Receipts wait behind an open statement. */
function tasks(s: Pending) {
  const receipts = tr("待核对 · %{n} 张凭证", { n: s.receipt_count });
  const single = s.pending_count === 1;
  const draft = single
    ? tr("核对草稿")
    : tr("AI 草稿 · %{pending_count} 条", { pending_count: s.pending_count });
  return [
    s.statement_pending
      ? {
          id: "resume-statement",
          target: "statement-file" as const,
          icon: "import" as const,
          label: s.receipt_count > 0 ? tr("请先完成账单核对") : tr("核对账单"),
          subtitle: s.receipt_count > 0 ? receipts : tr("继续未完成的导入"),
        }
      : s.receipt_count > 0 && {
          id: "review-receipts",
          target: "statement-import" as const,
          icon: "import" as const,
          label: receipts,
          subtitle: receiptInstruction(s.receipt_action) ?? tr("核对后入账"),
        },
    s.pending_count > 0 && {
      id: single ? "review-draft" : "records",
      target: single ? ("review-draft" as const) : ("records" as const),
      icon: "pencil" as const,
      label: draft,
      subtitle: s.pending_names.join(tr("、")) || tr("确认后才写入"),
    },
    s.review_ready &&
      (s.statement_pending || s.receipt_count > 0 || s.pending_count > 0) && {
        id: "review",
        target: "review" as const,
        icon: "sparkle" as const,
        label: tr("上周解读待生成"),
        subtitle: undefined,
      },
  ].filter((task) => !!task);
}

/** One thing to deal with now. Anything else waits behind a count. */
export function Attention(props: TodayActions & { summary: Pending; host: boolean }) {
  const p = palette();
  const open = signal(false);
  const urgent = signal(0);
  const insight = signal(0);
  const own = computed(() => tasks(props.summary));
  const total = computed(() => urgent() + own().length + insight());
  const expanded = () => open() && total() > 1;
  const shown = computed(() => (expanded() ? own() : urgent() ? [] : own().slice(0, 1)));
  // A weekly reading can accompany a pending task but never occupies the row alone.
  const waiting = () => urgent() > 0 || own().length > 0;
  return (
    <View
      testID="today-attention"
      style={
        total() > 0
          ? {
              ...(waiting() ? glassStyle(p(), "pending") : {}),
              marginHorizontal: -8,
              paddingHorizontal: 12,
              paddingVertical: waiting() ? 4 : 0,
              flexDirection: expanded() ? "column" : "row",
              alignItems: expanded() ? "stretch" : "center",
              borderRadius: 16,
            }
          : {}
      }
    >
      <View style={expanded() || !total() ? {} : { flex: 1, minWidth: 0 }}>
        {props.host && (
          <DesignToday
            part="attention"
            limit={expanded() ? undefined : 1}
            onCount={(event) => urgent.set(event.value)}
          />
        )}
        <Each of={shown()} key={(task) => task.id}>
          {(task) => (
            <ActionRow
              id={task().id}
              leading={<DesignIcon icon={task().icon} size={18} tone="accent" />}
              label={task().label}
              subtitle={task().subtitle}
              accessibilityLabel={[task().label, task().subtitle].filter(Boolean).join(" · ")}
              run={() => props.action(task().target)}
            />
          )}
        </Each>
        {props.host && (
          <DesignToday
            part="insight"
            limit={expanded() || urgent() + own().length === 0 ? 1 : 0}
            onCount={(event) => insight.set(event.value)}
          />
        )}
      </View>
      {total() > 1 && (
        <Button
          testID="today-attention-more"
          accessibilityLabel={open() ? tr("收起") : tr("另有 %{n} 条", { n: total() - 1 })}
          accessibilityState={{ expanded: open() }}
          onPress={() => open.set(!open())}
          activeStyle={pressed("row")}
          style={{
            minHeight: p().touch,
            minWidth: p().touch,
            justifyContent: "center",
            flexDirection: "row",
            alignItems: "center",
            gap: 4,
            backgroundColor: "transparent",
          }}
        >
          <DesignText variant="subhead" tone="accent">
            {open() ? tr("收起") : `+${total() - 1}`}
          </DesignText>
          <DisclosureChevron expanded={open()} size={13} />
        </Button>
      )}
    </View>
  );
}
