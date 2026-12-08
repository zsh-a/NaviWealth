import { minorParts } from "naviwealth-sdk/assets/money";
import { shiftDay } from "naviwealth-sdk/dates";
import { command, type NativePageProps, useDay, useQuery } from "naviwealth-sdk/runtime";
import type { NaviExtension } from "naviwealth-sdk/types";
import {
  Action,
  Note,
  palette,
  ResourceState,
  Row,
  Screen,
  Section,
  textStyle,
} from "naviwealth-sdk/ui";
import { signal, Text, View } from "nsh";

type Period = "month" | "week";

function currency(minor: string): string {
  const { sign, decimal } = minorParts(minor);
  return `${sign}¥${decimal}`;
}

export function Page(props: NativePageProps) {
  const period = signal<Period>("month");
  const { day, error: clockError } = useDay();
  const amount = signal(3000);
  const error = signal<string | null>(null);
  const p = palette();
  const canRead = () => props.granted.includes("read-finance");
  const canPropose = () => props.granted.includes("propose-records");
  const spending = useQuery<NaviExtension.SpendingSummary>(
    props.extension,
    () => props.scope,
    () => {
      const current = day();
      return canRead() && current
        ? {
            type: "spending",
            from: period() === "month" ? `${current.slice(0, 7)}-01` : shiftDay(current, -6),
            to: current,
          }
        : null;
    },
    () => props.active !== false,
  );
  function propose() {
    error.set(null);
    void command(props.extension, props.scope, {
      type: "propose-records",
      records: [{ kind: "budget", day: day(), budget: { monthly: `${amount()}.00` } }],
    }).catch((problem) => error.set(String(problem)));
  }
  const content = (
    <View style={{ gap: 14 }}>
      {canRead() ? (
        <>
          <Section glass title="人民币净支出">
            <ResourceState resource={spending} />
            {() => {
              const data = spending.data();
              return (
                data && (
                  <>
                    <Text
                      style={{
                        color: p().ink,
                        ...textStyle("lead"),
                        fontVariant: ["tabular-nums"],
                      }}
                    >
                      {currency(data.total_minor)}
                    </Text>
                    <Note>{`${data.from} — ${data.to}`}</Note>
                    <Note>已确认的人民币支出，包含退款。</Note>
                  </>
                )
              );
            }}
            <Row>
              <Action
                label="本月至今"
                selected={period() === "month"}
                run={() => period.set("month")}
              />
              <Action
                label="近 7 天"
                selected={period() === "week"}
                run={() => period.set("week")}
              />
            </Row>
          </Section>
          {() => {
            const data = spending.data();
            return (
              data && (
                <Section glass title="支出分类">
                  {data.categories.length ? (
                    data.categories.slice(0, 10).map(({ name, minor }) => (
                      <View
                        style={{ flexDirection: "row", justifyContent: "space-between", gap: 12 }}
                      >
                        <Text style={{ color: p().ink, flex: 1 }}>{name}</Text>
                        <Text style={{ color: p().ink, fontVariant: ["tabular-nums"] }}>
                          {currency(minor)}
                        </Text>
                      </View>
                    ))
                  ) : (
                    <Note>这段时间没有人民币支出记录。</Note>
                  )}
                  {data.category_count > 10 && (
                    <Note>
                      仅显示 {data.category_count} 个分类中金额排序前 10
                      项，净支出合计涵盖所有分类。
                    </Note>
                  )}
                </Section>
              )
            );
          }}
        </>
      ) : (
        <Note>允许读取财务数据后，即可查看已确认账本的消费统计。</Note>
      )}
      <Section glass title="预算">
        {clockError() && <Note error>{clockError()}</Note>}
        {canPropose() ? (
          <>
            <Note>拟设月预算</Note>
            <View
              testID="extension-control-budget-yuan"
              style={{
                flexDirection: "row",
                alignItems: "center",
                justifyContent: "space-between",
              }}
            >
              <Action
                label="−"
                accessibilityLabel="Decrease 拟设月预算"
                disabled={amount() <= 100}
                run={() => amount.update((v) => v - 100)}
              />
              <Text
                style={{ ...textStyle("figure"), color: p().ink, fontVariant: ["tabular-nums"] }}
              >
                {amount()} 元
              </Text>
              <Action
                label="+"
                accessibilityLabel="Increase 拟设月预算"
                disabled={amount() >= 100000}
                run={() => amount.update((v) => v + 100)}
              />
            </View>
            <Action label="预览月预算草稿" primary disabled={!day()} run={propose} />
            <Note>拟议金额并非当前预算，只有在宿主草稿中确认后才会生效。</Note>
          </>
        ) : (
          <Note>允许此扩展提出预算草稿后，可在这里设置拟议金额；权限可在扩展详情中更改。</Note>
        )}
        {error() && <Note error>{error()}</Note>}
      </Section>
    </View>
  );
  return props.scope.type === "tab" ? <Screen title="消费与预算">{content}</Screen> : content;
}
