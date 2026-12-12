// Securities catalog (prototype): mainland, Hong Kong and US listings with demo closes dated 12月5日.
// Prices are 1/10000 of the trading currency. AI trade proposals match securities against it.
const NCAT = [
  { code: '510300', name: '沪深300ETF', market: 'SH', currency: 'CNY', kind: 'ETF', py: 'hs300', alias: ['沪深300'], close: 45832 },
  { code: '513100', name: '纳指100ETF', market: 'SH', currency: 'CNY', kind: 'ETF', py: 'nz100', alias: ['纳指'], close: 16000 },
  { code: '510500', name: '中证500ETF', market: 'SH', currency: 'CNY', kind: 'ETF', py: 'zz500', alias: ['中证500'], close: 59120 },
  { code: '159915', name: '创业板ETF', market: 'SZ', currency: 'CNY', kind: 'ETF', py: 'cyb', alias: ['创业板'], close: 22140 },
  { code: '515080', name: '中证红利ETF', market: 'SH', currency: 'CNY', kind: 'ETF', py: 'zzhl', alias: ['红利'], close: 15630 },
  { code: '518880', name: '黄金ETF', market: 'SH', currency: 'CNY', kind: 'ETF', py: 'hj', alias: ['黄金'], close: 61250 },
  { code: '02800', name: '盈富基金', market: 'HK', currency: 'HKD', kind: 'ETF', py: 'yfjj', alias: ['恒指', 'Tracker Fund'], close: 185200 },
  { code: '00700', name: '腾讯控股', market: 'HK', currency: 'HKD', kind: '股票', py: 'txkg', alias: ['腾讯', 'Tencent'], close: 4124000 },
  { code: '03033', name: '南方恒生科技', market: 'HK', currency: 'HKD', kind: 'ETF', py: 'nfhskj', alias: ['恒生科技'], close: 43600 },
  { code: 'VOO', name: 'Vanguard S&P 500 ETF', market: 'US', currency: 'USD', kind: 'ETF', py: 'voo', alias: ['标普500', 'S&P 500'], close: 5382000 },
  { code: 'QQQ', name: 'Invesco QQQ Trust', market: 'US', currency: 'USD', kind: 'ETF', py: 'qqq', alias: ['纳斯达克', '纳指'], close: 5123000 },
  { code: 'AAPL', name: 'Apple', market: 'US', currency: 'USD', kind: '股票', py: 'aapl', alias: ['苹果'], close: 2285000 }
];
