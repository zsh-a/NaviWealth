import { Progress } from "nsh/base";
import { type NativePageProps, useOwnEvents } from "../../native-sdk/runtime";
import { Note, palette, Section } from "../../native-sdk/ui";

const kinds = ["vitd", "fishoil"];
export function Contribution(props: NativePageProps) {
  const observations = useOwnEvents(props.extension, () => props.scope);
  const p = palette();
  const count = () => {
    const data = observations.data();
    if (!data) {
      return null;
    }
    return new Set(
      data.events
        .filter((event) => event.day === data.today && kinds.includes(event.kind_id))
        .map((event) => event.kind_id),
    ).size;
  };
  return (
    <Section glass title="Supplements today">
      {observations.error() && <Note error>{observations.error()}</Note>}
      {() => {
        const value = count();
        return value === null ? (
          <Note>Loading…</Note>
        ) : (
          <Progress
            accessibilityLabel="Daily check-in"
            value={value * 50}
            trackStyle={{ height: 6, borderRadius: 3, backgroundColor: p().line }}
            indicatorStyle={{ height: 6, borderRadius: 3, backgroundColor: p().accentInk }}
          >
            <Note>{value} / 2</Note>
          </Progress>
        );
      }}
    </Section>
  );
}
