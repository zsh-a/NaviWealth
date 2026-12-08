import assert from 'node:assert/strict';
import test from 'node:test';
import { base64, identify, initialization, Protocol, readPacket } from '../src/protocol.ts';

// Attributed Mzdyl/ant-afu-welland-scale captured wire fixtures.
const stable=Uint8Array.from(Buffer.from('AC298068E2C2020005400000000000000029D511','hex'));
const adc=Uint8Array.from(Buffer.from('AC290200020501D8018068E2C20000000029D60E','hex'));
const profile={height_cm:170,age_years:23,sex:'male'};
const identity={deviceType:39,protocolVersion:2};
function changed(frame,mutate) {
  const data=frame.slice(); mutate(data); data[19]=data.slice(2,19).reduce((a,b)=>a+b,0)&31; return base64(data);
}
test('captured D5 and D6 preserve grams and resistance; duplicate or unusable frames retain evidence',()=>{
  const session=new Protocol();
  assert.deepEqual(readPacket(stable),{kind:'weight',weight_grams:58050,stable:true});
  assert.deepEqual(readPacket(adc),{kind:'impedance',weight_grams:58050,adc:[517,472]});
  assert.deepEqual(session.feed(base64(stable)),{weight_grams:58050,resistance_ohm:null});
  assert.deepEqual(session.feed(base64(adc)),{weight_grams:58050,resistance_ohm:517});
  assert.equal(session.feed(base64(adc)),undefined);
  assert.equal(session.feed(base64(stable)),undefined);
  assert.equal(session.feed(changed(adc,d=>d.fill(0,4,8))),undefined);
  assert.deepEqual(session.feed(changed(adc,d=>{d[4]=0;d[5]=100})),{weight_grams:58050,resistance_ohm:100});
});
test('dynamic weights clear drafts and mismatched or malformed frames cannot mix loads',()=>{
  const session=new Protocol();
  assert.throws(()=>session.feed(base64(adc)),/stale/);
  session.feed(base64(stable));
  assert.equal(session.feed(changed(stable,d=>d[2]&=127)),null);
  assert.deepEqual(session.reading,{weight_grams:58050,stable:false});
  assert.throws(()=>session.feed(base64(adc)),/stale/);
  session.feed(base64(stable));
  assert.throws(()=>session.feed(changed(adc,d=>d[12]++)),/stale/);
  assert.equal(session.latest,null);
  session.feed(base64(stable));
  assert.throws(()=>session.feed(base64(adc.slice(0,19))),/packet/);
  assert.equal(session.latest,null);
});
test('verified manufacturer and service metadata identify the exact supported protocol',()=>{
  const data='AQIDBAUGAg==';
  const device={name:'AFU-WL-TZ-A1',manufacturerData:{'10156':data}};
  assert.deepEqual(identify(device),identity);
  assert.deepEqual(identify({...device,manufacturerData:{},serviceData:{'000027ac-0000-1000-8000-00805f9b34fb':data}}),identity);
  assert.equal(identify({...device,name:'Other'}),null);
  assert.equal(identify({...device,manufacturerData:{}}),null);
  assert.equal(identify({...device,serviceData:{'27ac':'AQIDBAUGAQ=='}}),null);
  assert.equal(identify({...device,manufacturerData:{'10156':'AQIDBAUGAw=='}}),null);
});
test('profile initialization is exact, including timezone, checksum, flags, and A1 clock-first variant',()=>{
  const commands=initialization(profile,0x12345678,32,identity,'AFU-WL-TZ-A1');
  assert.equal(commands.length,2);
  assert.deepEqual([...commands[0].slice(0,8)],[0xac,39,8,0x12,0x34,0x56,0x78,32]);
  assert.equal(commands[0][18],0xdf);
  assert.deepEqual([...commands[1].slice(0,14)],[0xac,39,0x12,0x34,0x56,0x78,32,0,1,170,0,0,23,1]);
  assert.equal(commands[1][16],3);
  assert.equal(commands[1][18],0xd0);
  for(const packet of commands) assert.equal(packet[19],packet.slice(2,19).reduce((a,b)=>a+b,0)&255);
  assert.equal(initialization(profile,0x12345678,-12,identity,'AFU-WL').length,1);
  assert.throws(()=>initialization(profile,0,57,identity,'AFU-WL'));
});
