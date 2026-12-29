import { section } from "naviwealth-sdk/runtime";
import { FocusBand, Reveal } from "naviwealth-sdk/ui";
import { computed, signal, View } from "nsh";
import type { Summary, TodayActions } from "./format";
import { Intake, Macros, paired, Spending } from "./totals";
export function Overview(props: TodayActions & { current: () => Summary }) {
  const { current, action } = props;
  const macros = signal(false);
  const nutrition = section(() => current().nutrition);
  const goal = computed(() => current().goal_kcal);
  const spending = section(() => {
    const { spending, spending_count, budget } = current();
    return { spending, spending_count, budget };
  });
  const showIntake = computed(
    () => !!nutrition() || goal() !== null || current().has_favorites || !!current().missing_meal,
  );
  const columns = computed(() => showIntake() && paired(current()));
  return (
    <FocusBand testID="today-totals">
      <Reveal
        open={macros() && !!nutrition()}
        gap={8}
        content={() => {
          const n = nutrition();
          return n && <Macros nutrition={n} />;
        }}
      >
        <View
          style={{
            flexDirection: columns() ? "row" : "column",
            gap: columns() ? 24 : 12,
          }}
        >
          <Spending
            summary={spending()}
            paired={columns()}
            level={columns() && goal() !== null}
            action={action}
          />
          {showIntake() && (
            <Intake
              nutrition={nutrition()}
              goal={goal()}
              paired={columns()}
              action={action}
              level={columns() && !!spending().budget}
              expanded={macros()}
              toggle={() => macros.set(!macros())}
            />
          )}
        </View>
      </Reveal>
    </FocusBand>
  );
}
