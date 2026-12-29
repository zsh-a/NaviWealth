package com.naviwealth.app

/** A wallet owns one receipt identity even when several apps report the payment. */
internal enum class PaymentWallet(
    val source: String,
    val heading: String,
    val referenceField: String,
    val prefix: String,
    val screenPackage: String,
) {
    WECHAT("wechat", "微信支付", "交易单号", "wx", "com.tencent.mm"),
    ALIPAY("alipay", "支付宝", "交易订单号", "ali", "com.eg.android.AlipayGphone"),
    JD("jd", "京东支付", "交易订单号", "jd", "com.jingdong.app.mall");

    fun funding(raw: String) = if (this == JD) JdPayment.method(raw) else raw

    fun receipt(
        status: String, timestamp: String, amount: String, reference: String,
        merchant: String?, method: String?, observed: Boolean,
    ): String = buildList {
        add(heading)
        add("交易类型：商户消费")
        add("交易状态：$status")
        add(if (observed) "通知时间：$timestamp" else "支付时间：$timestamp")
        add("实付金额：¥$amount")
        add("$referenceField：$reference")
        if (!merchant.isNullOrEmpty()) add("交易对方：$merchant")
        if (!method.isNullOrEmpty()) add("支付方式：$method")
    }.joinToString("\n")

    companion object {
        fun screen(pkg: String?) = entries.firstOrNull { it.screenPackage == pkg }
        fun notification(pkg: String) = if (pkg == "com.jd.jrapp") JD else screen(pkg)
    }
}

/** Only explicit funding evidence can select Baitiao. Neither the app nor a promotion can. */
internal object JdPayment {
    const val BAITIAO = "京东白条"
    val noticeTitles = setOf("京东支付", "京东", "京东金融", "京东商城", "京东付款", "京东金融支付", "付款提醒", "支付提醒")
    val baitiaoTitle = Regex("^(?:京东)?白条(?:(?:消费|支付|付款)(?:成功|提醒)?)?$")
    val blocked = Regex("还款|待还|应还|退款|退货|退回|额度|可用余额|借款|提现|充值|转账|失败|已取消|待付款|待支付|未支付|未付款|验证码|每期|月供|首付|待扣款|未完成|已关闭|交易关闭|组合支付|混合支付")
    val successTitles = setOf("京东支付成功", "京东白条支付成功", "白条支付成功")
    private val baitiao = Regex("^(?:京东)?白条(?:支付|分期|[（(]?(?:不分期|分期[ ]?[0-9]{1,2}期|[0-9]{1,2}期(?:免息)?)[）)]?)?$")
    fun method(value: String) = if (baitiao.matches(value)) BAITIAO else value
}
