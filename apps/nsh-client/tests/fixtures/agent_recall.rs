pub const CASES: [(&str, [&str; 3]); 16] = [
    ("每月房租八千元", ["房租", "住房费用", "租房花了多少"]),
    ("工作日午饭吃素", ["午饭", "工作日午餐", "工作日吃什么"]),
    ("晚上经常失眠", ["失眠", "晚上睡不好", "睡眠质量"]),
    ("最近在控制糖分", ["控制糖分", "饮料少糖", "下午茶喝什么"]),
    ("出差报销单独统计", ["报销", "出差如何统计", "差旅费用"]),
    ("早餐常吃燕麦", ["早饭", "燕麦", "早餐习惯"]),
    ("每周游泳两次", ["游泳", "每周去泳池几次", "游泳频率"]),
    ("周末骑车去公园", ["骑车", "周末出行", "去公园"]),
    (
        "My monthly coffee budget is 250.",
        ["coffee budget", "cofee", "How much can I spend on coffee?"],
    ),
    (
        "I pay for groceries with a debit card.",
        ["groceries", "debit card", "grocery payments"],
    ),
    (
        "I prefer short replies in Chinese.",
        ["short replies", "Chinese", "response language"],
    ),
    (
        "Keep dividend income separate.",
        ["dividend", "income", "dividends"],
    ),
    (
        "I walk for trips under two kilometres.",
        ["walk", "kilometres", "short trips"],
    ),
    (
        "My salary arrives on Friday.",
        ["salary", "payday", "Friday"],
    ),
    (
        "Review subscriptions every quarter.",
        ["subscriptions", "quarter", "subscription review"],
    ),
    (
        "I share the electricity bill with a roommate.",
        ["electricity", "roommate", "power bill"],
    ),
];
pub const UNRELATED: [&str; 12] = [
    "天气预报",
    "护照",
    "星座",
    "修理空调",
    "怎么写诗",
    "🪐",
    "geology",
    "world capital",
    "volcano",
    "write a poem",
    "paint a landscape",
    "What is the weather?",
];
