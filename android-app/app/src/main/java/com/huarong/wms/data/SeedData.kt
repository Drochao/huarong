package com.huarong.wms.data

object SeedData {

    fun newAppData(today: String = DateUtil.today()): AppData {
        // 演示种子数据整体平移到"今天"，保证仓租天数与原型一致
        val offset = DateUtil.daysBetween(today, Warehouse.BASE_DATE)
        fun d(s: String) = DateUtil.addDays(s, offset)

        val inventory = mutableListOf(
            // 38.5 方 / 6930kg 实际占用在 B-02（见下方 slots），记录库位须与占用一致
            InventoryItem("IN-0912", 1, "家具", d("2026-09-12"), 120, 38.5, 6930, "D2", mark = "AG-02", slot = "B-02"),
            InventoryItem("IN-0928", 2, "五金", d("2026-09-28"), 80, 22.0, 12100, "D2", mark = "HX-01", slot = "A-06"),
            InventoryItem("IN-1002", 1, "纸箱", d("2026-10-02"), 200, 41.2, 3708, "D2", mark = "AG-03", slot = "B-05"),
            InventoryItem("IN-1015", 2, "电器", d("2026-10-15"), 30, 16.8, 4200, "D3", status = "out", mark = "HX-01", slot = ""),
            InventoryItem("IN-1021", 3, "塑料粒", d("2026-10-21"), 60, 18.6, 7812, "D3", mark = "JL-01", slot = "C-01"),
            InventoryItem("IN-1026", 4, "瓷砖", d("2026-10-26"), 40, 12.8, 10880, "D4", mark = "SLD-01", slot = "E-01"),
            InventoryItem("IN-1103", 1, "家具", d("2026-11-03"), 25, 8.4, 1512, "D2", mark = "AG-01", slot = "A-03"),
            InventoryItem("IN-1107", 1, "家具", d("2026-11-07"), 30, 5.5, 990, "D2", mark = "AG-02", slot = "A-05", by = "DEV-0031"),
            InventoryItem("IN-1106", 2, "电器", d("2026-11-06"), 30, 9.8, 2450, "D4", mark = "HX-01", slot = "F-01")
        )

        val outs = mutableListOf(
            OutRecord(
                "OUT-1016", "IN-1015", "D3", d("2026-10-16"), "15:22",
                rent = 0.0, cbm = 16.8, wt = 4200, ctns = 30, part = false
            )
        )

        val fees = mutableListOf(
            FeeRecord("FEE-0003", 1, "特殊人工", 180.0, false, d("2026-11-05"), "D2", "入库", "IN-1103", "DEV-0031"),
            FeeRecord("FEE-0002", 1, "快递费", 45.0, true, d("2026-11-04"), "D2", "入库", "IN-1103", "DEV-0031"),
            FeeRecord("FEE-0001", 2, "叉车装卸", 60.0, false, d("2026-10-20"), "D2", "入库", "IN-0928", "DEV-0031")
        )

        val slots = mutableListOf(
            Slot("A-03", "D2", 12.0, 8.4, 4000, 1512, "R1", 2, 1, "AG-01"),
            Slot("A-05", "D2", 12.0, 5.5, 4000, 990, "R1", 2, 1, "AG-02"),
            Slot("A-06", "D2", 24.0, 22.0, 16000, 12100, "R1", 3, 2, "HX-01"),
            Slot("B-02", "D2", 45.0, 38.5, 12000, 6930, "R1", 1, 1, "AG-02"),
            Slot("B-05", "D2", 48.0, 41.2, 9000, 3708, "R1", 3, 1, "AG-03"),
            Slot("C-01", "D3", 40.0, 18.6, 14000, 7812, "R3", 1, 3, "JL-01"),
            Slot("E-01", "D4", 30.0, 12.8, 16000, 10880, "R4", 1, 4, "SLD-01"),
            Slot("F-01", "D4", 20.0, 9.8, 6000, 2450, "", 0, 2, "HX-01")
        )

        return AppData(
            inventory = inventory,
            outs = outs,
            fees = fees,
            slots = slots,
            device = DeviceInfo(bound = true, no = "DEV-0031", wh = "D2"),
            seq = 1,
            feeSeq = 1,
            stSeq = 0
        )
    }
}
