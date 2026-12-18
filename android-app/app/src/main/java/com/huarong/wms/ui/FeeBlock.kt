package com.huarong.wms.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.huarong.wms.data.DraftFee
import com.huarong.wms.data.Warehouse

@Composable
fun FeeBlock(
    scope: String,
    fees: List<DraftFee>,
    onAdd: (Int) -> Unit,
    onTogglePaid: (Int) -> Unit,
    onDelete: (Int) -> Unit,
    onAmtChange: (Int, Double) -> Unit
) {
    val cats = Warehouse.FEE_CATS[scope] ?: emptyList()
    Column(
        Modifier
            .fillMaxWidth()
            .background(Color.White, RoundedCornerShape(12.dp))
            .border(1.dp, WmsColors.Line, RoundedCornerShape(12.dp))
            .padding(horizontal = 12.dp, vertical = 8.dp)
    ) {
        Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
            Text("现场杂费", fontSize = 12.sp, fontWeight = FontWeight.Bold, color = WmsColors.Muted)
            Text(" · 可不填", fontSize = 12.sp, color = WmsColors.Muted)
            Box(Modifier.weight(1f))
            Text("未付随仓租结算", fontSize = 11.sp, color = WmsColors.Muted)
        }
        Row(
            Modifier
                .fillMaxWidth()
                .horizontalScroll(rememberScrollState())
                .padding(top = 6.dp),
            horizontalArrangement = Arrangement.spacedBy(5.dp)
        ) {
            cats.forEachIndexed { idx, cat ->
                val on = fees.any { it.item == cat.first }
                Box(
                    Modifier
                        .background(if (on) WmsColors.BrandSoft else Color.White, RoundedCornerShape(20.dp))
                        .border(1.dp, if (on) WmsColors.Brand else WmsColors.Line, RoundedCornerShape(20.dp))
                        .clickable { onAdd(idx) }
                        .padding(horizontal = 9.dp, vertical = 4.dp)
                ) {
                    Text(
                        (if (on) "✓ " else "+ ") + cat.first,
                        fontSize = 11.5.sp, fontWeight = FontWeight.SemiBold,
                        color = if (on) WmsColors.Brand else WmsColors.Dim
                    )
                }
            }
        }
        if (fees.isNotEmpty()) {
            DividerLine()
            fees.forEachIndexed { idx, fee ->
                Row(
                    Modifier.fillMaxWidth().padding(vertical = 4.dp),
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    Text(
                        fee.item, fontSize = 12.5.sp, color = WmsColors.Ink,
                        modifier = Modifier.weight(1f), maxLines = 1
                    )
                    Text("¥", fontSize = 12.sp, color = WmsColors.Dim)
                    AmountField(
                        value = fee.amt,
                        onValueChange = { onAmtChange(idx, it) },
                        modifier = Modifier.width(64.dp)
                    )
                    Box(Modifier.width(6.dp))
                    Box(
                        Modifier
                            .background(
                                if (fee.paid) WmsColors.SuccessSoft else WmsColors.WarningSoft,
                                RoundedCornerShape(6.dp)
                            )
                            .border(
                                1.dp,
                                if (fee.paid) WmsColors.Success else WmsColors.Warning,
                                RoundedCornerShape(6.dp)
                            )
                            .clickable { onTogglePaid(idx) }
                            .padding(horizontal = 6.dp, vertical = 3.dp)
                    ) {
                        Text(
                            if (fee.paid) "已付" else "未付",
                            fontSize = 11.5.sp, fontWeight = FontWeight.Bold,
                            color = if (fee.paid) WmsColors.Success else WmsColors.Warning
                        )
                    }
                    Box(
                        Modifier
                            .clickable { onDelete(idx) }
                            .padding(horizontal = 8.dp, vertical = 4.dp)
                    ) {
                        Text("×", fontSize = 15.sp, color = WmsColors.Muted)
                    }
                }
            }
            DividerLine()
            val total = fees.sumOf { it.amt }
            val unpaid = fees.filter { !it.paid }.sumOf { it.amt }
            Row(Modifier.fillMaxWidth().padding(top = 5.dp)) {
                Text(
                    "杂费合计 " + Warehouse.money(total) +
                        if (unpaid > 0) " · 未付 " + Warehouse.money(unpaid) else " · 全部已付",
                    fontSize = 12.sp, color = WmsColors.Muted
                )
            }
        }
    }
}
