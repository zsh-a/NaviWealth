// Synthetic fixtures for the V5 prototype. Money is integer minor units (fen).
const NW = (() => {
  'use strict';
  const today = { key: '2026-12-05', label: '12月5日', weekday: '周六', now: '15:20' };

  const days = [
    { key: '2026-12-05', label: '12月5日', weekday: '周六 · 今天', records: [
      { id: 'weight', kind: 'body', title: '记录体重', time: '14:20', note: '体脂秤 · 体脂 21.2%', value: '68.4 kg', icon: 'weight' },
      { id: 'lunch-payment', kind: 'money', title: '午间用餐', time: '12:35', note: '招商银行 · 餐饮', minor: -4800, icon: 'wallet' },
      { id: 'lunch', kind: 'food', title: '午餐', time: '12:30', note: '鸡肉藜麦碗', kcal: 620, macros: '42g / 65g / 21g', photo: true, icon: 'meal' },
      { id: 'household', kind: 'money', title: '日用采购', time: '10:05', note: '支付宝 · 日用', minor: -8250, icon: 'wallet' },
      { id: 'commute', kind: 'money', title: '地铁通勤', time: '08:10', note: '支付宝 · 交通', minor: -600, icon: 'train' },
      { id: 'breakfast', kind: 'food', title: '早餐', time: '07:35', note: '燕麦、牛奶与鸡蛋', kcal: 860, macros: '44g / 107g / 29g', icon: 'meal' }
    ] },
    { key: '2026-12-04', label: '12月4日', weekday: '周五', records: [
      { id: 'garmin-1204', kind: 'body', title: 'Garmin 每日汇总', time: '23:50', note: '消耗 2,310 kcal · 睡眠 7小时05分 · 身体电量 58', value: '2,310 kcal', icon: 'watch' },
      { id: 'dinner-1204', kind: 'food', title: '晚餐', time: '19:10', note: '番茄牛腩饭', kcal: 720, macros: '38g / 92g / 22g', icon: 'meal' },
      { id: 'market-1204', kind: 'money', title: '超市', time: '18:40', note: '招商银行 · 日用', minor: -12680, icon: 'wallet' },
      { id: 'lunchpay-1204', kind: 'money', title: '午间用餐', time: '12:20', note: '支付宝 · 餐饮', minor: -3600, icon: 'wallet' },
      { id: 'lunch-1204', kind: 'food', title: '午餐', time: '12:15', note: '鸡胸沙拉与糙米', kcal: 650, macros: '46g / 70g / 18g', icon: 'meal' },
      { id: 'weight-1204', kind: 'body', title: '记录体重', time: '07:50', note: '体脂秤 · 体脂 21.4%', value: '68.6 kg', icon: 'weight' }
    ] },
    { key: '2026-12-03', label: '12月3日', weekday: '周四', records: [
      { id: 'garmin-1203', kind: 'body', title: 'Garmin 每日汇总', time: '23:50', note: '消耗 2,240 kcal · 睡眠 7小时38分 · 身体电量 66', value: '2,240 kcal', icon: 'watch' },
      { id: 'refund-1203', kind: 'money', title: '网购退款', time: '20:05', note: '招商银行 · 退款', minor: 5900, icon: 'wallet' },
      { id: 'dinner-1203', kind: 'food', title: '晚餐', time: '19:30', note: '清蒸鱼与米饭', kcal: 640, macros: '40g / 75g / 16g', icon: 'meal' },
      { id: 'commute-1203', kind: 'money', title: '地铁通勤', time: '08:10', note: '支付宝 · 交通', minor: -600, icon: 'train' }
    ] }
  ];

  // Recognition drafts awaiting explicit confirmation (today).
  const drafts = [
    { id: 'coffee', kind: 'money', title: '瑞幸咖啡', time: '15:10', note: '支付宝 · 餐饮', minor: -1800, icon: 'wallet', source: '照片识别', check: '商户与金额来自小票，付款账户请确认' },
    { id: 'snack', kind: 'food', title: '下午加餐', time: '15:12', note: '希腊酸奶与蓝莓', kcal: 180, macros: '12g / 18g / 6g', icon: 'meal', source: '照片识别', check: '份量按 1 杯（200 g）估算' }
  ];

  const health = { goalKcal: 2000, macros: [['蛋白质', '86 g'], ['碳水', '172 g'], ['脂肪', '50 g']],
    weight: '68.4', sleep: [7, 42], bodyBattery: 64, burnedKcal: 1640, burnedAsOf: '15:00' };

  const accounts = [
    { id: 'cmb', name: '招商银行', type: '银行账户', icon: 'bank', minor: 11832000 },
    { id: 'alipay', name: '支付宝', type: '数字钱包', icon: 'wallet', minor: 4168000 },
    { id: 'card', name: '招行信用卡', type: '负债 · 12月18日还款', icon: 'card', minor: -1800000 },
    // Deactivated accounts stay in the ledger: hidden from lists and pickers, still counted in net worth.
    { id: 'oldpay', name: '工资卡（旧）', type: '银行账户', icon: 'bank', minor: 0, archived: '10月8日' }
  ];
  // Quantity, price and cost are exact decimals stored as integer units of 1/10000.
  const holdings = [
    { id: 'csi300', name: '沪深300 ETF', assetClass: 'A股指数', code: '510300', qty: 62500, price: 45832, cost: 41760, priceDate: '12月5日收盘', icon: 'holding' },
    { id: 'ndx100', name: '纳指100 ETF', assetClass: '海外指数', code: '513100', qty: 125000, price: 16000, cost: 16800, priceDate: '12月4日收盘', icon: 'holding' }
  ];

  const ranges = [
    { id: '7d', label: '7天', start: [2026, 11, 28], values: [62611000, 62650000, 62598000, 62702000, 62760000, 62731000, 62790000, 62845000] },
    { id: '30d', label: '30天', start: [2026, 11, 5], values: [62021000, 62078000, 62050000, 62146000, 62198000, 62162000, 62235000, 62271000, 62260000, 62348000, 62322000, 62452000, 62502000, 62560000, 62512000, 62633000, 62610000, 62692000, 62734000, 62845000] },
    { id: '90d', label: '90天', start: [2026, 9, 6], values: [60210000, 60436000, 60318000, 60604000, 60780000, 60945000, 60839000, 61210000, 61348000, 61242000, 61573000, 61725000, 61792000, 62021000, 62198000, 62260000, 62452000, 62633000, 62734000, 62845000] },
    { id: '1y', label: '1年', start: [2025, 12, 5], values: [55860000, 56640000, 56930000, 56380000, 57220000, 57910000, 57530000, 58150000, 59010000, 58580000, 59390000, 60070000, 59860000, 60580000, 61220000, 60870000, 61680000, 62090000, 62450000, 62845000] },
    { id: 'ytd', label: '今年', start: [2025, 12, 31], values: [56120000, 56540000, 56210000, 56980000, 57610000, 57330000, 57960000, 58830000, 58410000, 59260000, 59970000, 59720000, 60490000, 61150000, 60790000, 61610000, 62040000, 62410000, 62650000, 62845000] },
    { id: 'all', label: '全部', start: [2025, 3, 1], values: [38600000, 40120000, 41350000, 42980000, 44010000, 45760000, 46900000, 48330000, 49120000, 50870000, 52310000, 53640000, 55020000, 56110000, 57480000, 58690000, 59870000, 61020000, 62110000, 62845000] }
  ];

  const weekCats = [['餐饮', 51200, 58000], ['日用', 39850, 31000], ['娱乐', 18000, 35000], ['其他', 10000, 12000], ['交通', 9600, 10200]];
  const monthCats = [['餐饮', 208000, 215000], ['日用', 132000, 118000], ['娱乐', 76000, 104000], ['其他', 60000, 60000], ['交通', 38600, 41000]];
  const monthIntake = [1840, 1980, 2060, 1790, 1900, 2120, 1860, 1760, 1950, 2010, 1830, 1880, 2090, 1820, 1700, 1930, 2040, 1870, 1910, 2150, 1790, 1760, 1820, 2080, 1740, 1880, 1990, 1750, 1960, 2050];

  const review = {
    week: {
      range: '11月23日—29日', compare: '与11月16日—22日比较 · 饮食与体重记录完整',
      headline: ['支出比上周少 12%，', '体重轻了 0.4 kg。'],
      spend: 128650, prevSpend: 146200, budget: 150000, cats: weekCats,
      netChange: 183350, holdingsChange: 312000, accountsChange: -128650,
      holdingMoves: [['沪深300 ETF', 438000], ['纳指100 ETF', -126000]],
      intake: [1760, 1820, 2080, 1740, 1880, 1990, 1750], intakeStartDay: 23,
      macros: [['蛋白质', '92 g'], ['碳水', '228 g'], ['脂肪', '58 g']],
      garmin: [['日均消耗', '2,180', 'kcal'], ['平均睡眠', '7小时42分', ''], ['身体电量', '61', '均值']],
      weights: [69.1, 69.0, 69.0, 68.9, 68.8, 68.8, 68.7], weightDays: '记录 7 天'
    },
    month: {
      range: '11月1日—30日', compare: '与10月完整记录比较 · 饮食与体重记录完整',
      headline: ['支出比10月少 4.3%，', '体重轻了 1.5 kg。'],
      spend: 514600, prevSpend: 538000, budget: 650000, cats: monthCats,
      netChange: 1047400, holdingsChange: -238000, accountsChange: 1285400,
      // Cash flow: income − spending − buys = retained = accountsChange (2,300,000 − 514,600 − 500,000 = 1,285,400).
      income: [['工资', 2267900], ['理财收益', 32100]], invested: 500000,
      holdingMoves: [['沪深300 ETF', 412000], ['纳指100 ETF', -650000]],
      intake: monthIntake, intakeStartDay: 1,
      macros: [['蛋白质', '90 g'], ['碳水', '236 g'], ['脂肪', '60 g']],
      garmin: [['日均消耗', '2,210', 'kcal'], ['平均睡眠', '7小时34分', ''], ['身体电量', '59', '均值']],
      weights: [70.2, 70.1, 70.1, 70.0, 69.9, 69.9, 69.8, 69.7, 69.7, 69.6, 69.6, 69.5, 69.5, 69.4, 69.4, 69.3, 69.3, 69.2, 69.2, 69.1, 69.1, 69.0, 69.0, 68.9, 68.9, 68.8, 68.8, 68.8, 68.7, 68.7], weightDays: '记录 30 天'
    }
  };

  return { today, days, drafts, health, accounts, holdings, ranges, review };
})();
