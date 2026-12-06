// biome-ignore lint/correctness/noUnusedImports: NSH transforms native JSX into NaviUI.h calls.
import * as NaviUI from "../../sdk/ui";
import { type Activity, type Category, categoryLabel, confirmedLabels } from "./activity";

function ActivityRow({
  activity,
  index,
  deleting,
}: {
  activity: Activity;
  index: number;
  deleting: boolean;
}): JSX.Element {
  return (
    <stack>
      <list
        items={[
          {
            title: categoryLabel(activity.kind),
            value: `${activity.count} 条`,
            sub: activity.day,
          },
        ]}
      />
      {activity.kind === "record-confirmed" && (
        <text text={`记录类型：${confirmedLabels(activity.kinds)}`} />
      )}
      {deleting ? (
        [
          <text text="删除这条已保存的活动摘要？原始记录不会改变。" />,
          <button label="确认删除日志" action="confirm-delete" payload={{ id: activity.id }} />,
          <button label="取消删除" action="cancel-delete" />,
        ]
      ) : (
        <button label="删除日志" action={`ask-delete-${index}`} payload={{ id: activity.id }} />
      )}
    </stack>
  );
}

export function Journal({
  category,
  page,
  activities,
  deleting,
  observing,
}: {
  category: Category;
  page: NaviExtension.Page<NaviExtension.PrivateRow>;
  activities: Activity[];
  deleting: string | null;
  observing: boolean;
}): JSX.Element {
  return (
    <stack>
      <card title="记录活动">
        <text
          text={
            observing
              ? "事件观察已开启。确认记录或导入后，只有你应用建议，活动摘要才会保存。"
              : "事件观察未授权；可在扩展详情中开启。已保存的活动仍可查看和管理。"
          }
        />
        <text text="只保留活动日期、类型和数量，不读取金额、食物、身体数值或对话内容。" />
        <control
          control={{
            key: "category",
            binding: "state",
            label: "活动类型",
            value: category,
            spec: {
              type: "chips",
              options: [
                { value: "all", label: "全部" },
                { value: "record-confirmed", label: "记录确认" },
                { value: "import-committed", label: "账单导入" },
              ],
            },
          }}
        />
      </card>
      <card title="已保存日志">
        <text text={`共 ${page.total} 条活动`} />
        {page.total === 0 ? (
          <text text="暂无符合条件的活动摘要。" />
        ) : (
          [
            activities.map((activity, index) => (
              <ActivityRow activity={activity} index={index} deleting={activity.id === deleting} />
            )),
            <text
              text={`第 ${page.offset + 1}–${page.offset + page.items.length} 条 / 共 ${page.total} 条`}
            />,
            page.offset > 0 && (
              <button
                label="上一页活动"
                action="journal-prev"
                payload={{ offset: Math.max(0, page.offset - page.limit) }}
              />
            ),
            page.offset + page.items.length < page.total && (
              <button
                label="下一页活动"
                action="journal-next"
                payload={{ offset: page.offset + page.limit }}
              />
            ),
            <text text="按活动日期排序，同一天内不表示先后顺序。" />,
          ]
        )}
      </card>
    </stack>
  );
}
