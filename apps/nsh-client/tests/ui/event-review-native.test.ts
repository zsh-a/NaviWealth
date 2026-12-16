import { expect, open, test } from "nsh/test";
import type { App } from "nsh/test";

async function reveal(app: App, selector: string, distance: number) {
  try { await app.scroll(selector, distance); }
  catch (error) { if (!String(error).includes("cannot scroll by")) throw error; }
}

// NW_PREVIEW=account,event-review NW_PREVIEW_BASE_URL=http://127.0.0.1:18799/v1
// The development host routes the real provider codec through this HTTP fixture.
function readingReply() {
  const result = {reading:[
    {text:"Logged severity: ",fact:null}, {text:null,fact:"event"},
    {text:". Coffee logged before the event: ",fact:null},{text:null,fact:"companion-coffee"},
    {text:". Sleep: ",fact:null},{text:null,fact:"sleep"},{text:".",fact:null},
  ],highlights:[],questions:["What else should I record?"]};
  const event = (type:string, body:Record<string,unknown>) => `event: ${type}\ndata: ${JSON.stringify({type,...body})}\n\n`;
  return {status:200,headers:{"content-type":"text/event-stream"},body:[
    event("message_start",{message:{id:"fixture",type:"message",role:"assistant",model:"review-fixture",content:[],stop_reason:null,usage:{input_tokens:12,output_tokens:0}}}),
    event("content_block_start",{index:0,content_block:{type:"tool_use",id:"review-result",name:"emit_result",input:{}}}),
    event("content_block_delta",{index:0,delta:{type:"input_json_delta",partial_json:JSON.stringify(result)}}),
    event("content_block_stop",{index:0}),
    event("message_delta",{delta:{stop_reason:"tool_use",stop_sequence:null},usage:{output_tokens:30}}),
    event("message_stop",{}),
  ].join("")};
}
test("Native event review grants, consent and exact reading", async () => {
  for (const colorScheme of ["light", "dark"] as const) {
    const app = await open("../..", {
      locale:"en-US", width:colorScheme === "light" ? 390 : 360,
      height:colorScheme === "light" ? 844 : 640, colorScheme, reducedMotion:true,
      network:{"POST http://127.0.0.1:18799/v1/messages":(request) => {
        expect(request.body).toContain("companion-coffee");
        return readingReply();
      }}, host:{params:{testMode:true}},
    });
    const snap = (name:string) => app.screenshot(`.nsh/v5-event-review-${colorScheme}-${name}.png`);
    await app.press("label:Settings");
    await reveal(app, "text:Personal Agent", 530);
    await app.press("text:Extensions");
    await app.press("text:日常追踪");
    await reveal(app, "text:Permissions", 520);
    await app.press("label:/^Permissions, /");
    await app.press("text:Read health summary");
    await app.press("text:Review an event with your model (only when tapped)");
    await reveal(app, "text:Permissions", colorScheme === "light" ? 420 : 620);
    await snap("grants");
    await app.press("label:Back"); await app.press("label:Back"); await app.press("label:Back");
    await app.waitFor("label:咖啡 +1 杯");
    await app.press("label:咖啡 +1 杯");
    await app.press("label:咖啡 +1 杯");
    await app.press("label:头疼");
    await app.waitFor("task-sheet >> text:3");
    await snap("scale");
    await app.press("text:3");
    await app.waitFor("text:Logged · 头疼 3/5");
    await app.waitFor("task-sheet", {state:"gone"});
    await app.press("label:Records");
    await app.press("label:Record type: Event");
    await app.press("text:头疼");
    await app.waitFor("text:AI review");
    await reveal(app, "text:Details", 230);
    await snap("detail");
    app.onDialog((dialog) => {
      expect(dialog.title).toBe("Send event review?");
      expect(dialog.message).toContain("2 杯");
      expect(dialog.message).toContain("http://127.0.0.1:18799/v1");
      return "Send review";
    });
    await app.press("text:AI review");
    await app.waitFor("text:Logged severity: 3/5. Coffee logged before the event: 2 杯. Sleep: 7 h 05 min.");
    await app.waitFor("task-sheet", {state:"gone"});
    await snap("receipt");
    await app.press("text:Show recorded figures");
    await app.waitFor("text:7 h 30 min");
    await reveal(app, "text:Hide recorded figures", 280);
    await snap("facts");
  }
}, 120000);
