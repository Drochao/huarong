package com.huarong.wms.data

object Warehouse {
    const val BASE_DATE = "2026-11-07"
    const val ADMIN_PWD = "1234"
    const val BIND_CODE = "482913"

    val CUSTOMERS = listOf(
        Customer(
            1, "阿里美", "AL GHEED", listOf(
                Rate("R101", "计费方案A", 3.5, 7, def = true),
                Rate("R102", "计费方案B", 4.0, 0)
            )
        ),
        Customer(2, "华兴", "HUA XING", listOf(Rate("R201", "计费方案A", 2.8, 5, def = true))),
        Customer(3, "金隆", "JIN LONG", listOf(Rate("R301", "计费方案A", 3.0, 7, def = true))),
        Customer(4, "顺利达", "SHUN LI DA", listOf(Rate("R401", "计费方案A", 3.2, 3, def = true)))
    )

    val PRODUCTS = listOf("家具", "五金", "塑料粒", "纸箱", "瓷砖", "电器")

    val DENSITY = mapOf(
        "家具" to 0.18, "五金" to 0.55, "塑料粒" to 0.42,
        "纸箱" to 0.09, "瓷砖" to 0.85, "电器" to 0.25
    )

    val WAREHOUSES = listOf(
        Triple("D2", "D2 仓", "一号库区 · 东门"),
        Triple("D3", "D3 仓", "一号库区 · 西门"),
        Triple("D4", "D4 仓", "二号库区")
    )

    val MARKS: Map<Int, List<Mark>> = mapOf(
        1 to listOf(
            Mark("AG-01", "迪拜单 · 整柜", "ALI MEI TRADING LLC\nDUBAI / U.A.E.\nP/O NO. 2410-01\nC/NO. 1-25"),
            Mark("AG-02", "阿布扎比单", "ALI MEI TRADING LLC\nABU DHABI / U.A.E.\nP/O NO. 2410-07\nC/NO. 1-18"),
            Mark("AG-03", "沙迦单", "ALI MEI TRADING LLC\nSHARJAH / U.A.E.\nP/O NO. 2411-03\nC/NO. 1-14")
        ),
        2 to listOf(Mark("HX-01", "五金 · 常规", "HUA XIN HARDWARE\nORDER HX-0928\nC/NO. 1-80")),
        3 to listOf(
            Mark("JL-01", "塑料粒 · 月度", "JIN LONG PLASTIC\nPP RESIN · MONTHLY\nC/NO. 1-60"),
            Mark("JL-02", "塑料粒 · 加急", "JIN LONG PLASTIC\nPP RESIN · URGENT\nC/NO. 1-30")
        ),
        4 to listOf(Mark("SLD-01", "瓷砖 · 工程单", "SHENG LI DECO\nTILES · PROJECT\nC/NO. 1-40"))
    )

    val FEE_CATS = mapOf(
        "in" to listOf(
            "卸货人工" to 60.0, "拆柜掏箱" to 150.0, "贴标" to 80.0,
            "加固打包" to 45.0, "叉车上架" to 40.0
        ),
        "out" to listOf(
            "装车人工" to 60.0, "出库加固" to 45.0, "拼柜" to 120.0,
            "代垫拖车" to 300.0, "快递发货" to 35.0
        )
    )

    fun customer(id: Int): Customer? = CUSTOMERS.firstOrNull { it.id == id }

    fun whName(code: String?): String = WAREHOUSES.firstOrNull { it.first == code }?.second ?: "—"

    fun markOf(custId: Int, no: String?): Mark? =
        MARKS[custId]?.firstOrNull { it.no == no }

    fun activeRates(c: Customer?): List<Rate> = c?.rates?.filter { it.active } ?: emptyList()

    fun defRate(c: Customer?): Rate =
        activeRates(c).firstOrNull { it.def } ?: activeRates(c).firstOrNull()
        ?: Rate("", "—", 0.0, 0)

    fun rateOf(c: Customer?, id: String?): Rate =
        c?.rates?.firstOrNull { it.id == id } ?: defRate(c)

    fun wtOf(product: String?, cbm: Double): Int =
        Math.round(cbm * (DENSITY[product ?: ""] ?: 0.3) * 1000).toInt()

    fun calc(item: InventoryItem, rate: Rate?, today: String): CalcResult {
        val c = customer(item.custId) ?: CUSTOMERS[0]
        val r = rate ?: defRate(c)
        val d = Math.max(0, DateUtil.daysBetween(today, item.inDate))
        val b = Math.max(0, d - r.free)
        return CalcResult(c, r, d, b, round2(b * item.cbm * r.price))
    }

    fun round2(v: Double): Double = Math.round(v * 100) / 100.0

    fun money(n: Double): String = "¥" + String.format("%.2f", n)

    fun num(n: Double): String =
        if (n == Math.floor(n)) n.toInt().toString() else String.format("%.1f", n)

    /** 同一批次在多个库位时按箱数/体积均分 */
    fun cellsOf(item: InventoryItem): List<AllocationCell> {
        var codes = item.slot.split(",").filter { it.isNotBlank() }
        if (codes.isEmpty()) codes = listOf("待落位")
        val n = codes.size
        var usedC = 0
        var usedV = 0.0
        return codes.mapIndexed { idx, code ->
            val c = if (idx == n - 1) Math.round(item.ctns - usedC.toDouble()).toInt()
                    else Math.round(item.ctns.toDouble() / n).toInt()
            val v = if (idx == n - 1) round2(item.cbm - usedV)
                    else round2(item.cbm / n)
            usedC += c
            usedV = round2(usedV + v)
            AllocationCell(item, code, c, v)
        }
    }

    /** 体积与承重双上限，宁可组合库位也不硬塞 */
    fun suggestSlot(slots: List<Slot>, wh: String, cbm: Double, wt: Int, mark: String): SlotSuggestion {
        val list = slots.filter { it.wh == wh }
        val fit = list.filter { it.cap - it.used > 0 && it.wcap - it.wused > 0 }
        val same = fit.filter { it.mark == mark }
        val sameFit = same.filter { it.cap - it.used >= cbm && it.wcap - it.wused >= wt }
        if (sameFit.isNotEmpty()) {
            // 同唛头优先，但必须满足体积与承重双上限
            return SlotSuggestion(sameFit.first(), true, sameFit)
        }
        // 同唛头库位都放不下时，回退到全量库位组合，不返回容量不足的单库位
        val empty = fit.filter { it.used <= 0 && it.wused <= 0 }
        val ordered = empty + fit.filter { it !in empty }
        val group = mutableListOf<Slot>()
        var remCbm = cbm
        var remWt = wt.toDouble()
        for (sl in ordered) {
            if (remCbm <= 0 || remWt <= 0) break
            val availCbm = Math.max(0.0, sl.cap - sl.used)
            val availWt = Math.max(0.0, (sl.wcap - sl.wused).toDouble())
            if (availCbm <= 0 || availWt <= 0) continue
            group.add(sl)
            remCbm -= Math.min(remCbm, availCbm)
            remWt -= Math.min(remWt, availWt)
        }
        val single = fit.firstOrNull { it.cap - it.used >= cbm && it.wcap - it.wused >= wt }
            ?: ordered.firstOrNull()
        return SlotSuggestion(single, false, group.ifEmpty { if (single != null) listOf(single) else emptyList() })
    }
}
