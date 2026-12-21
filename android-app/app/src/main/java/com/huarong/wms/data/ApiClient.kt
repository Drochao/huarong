package com.huarong.wms.data

import com.huarong.wms.BuildConfig
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import kotlinx.serialization.json.Json
import java.net.HttpURLConnection
import java.net.URL
import java.net.URLEncoder

class ApiException(
    val status: Int,
    val code: String,
    override val message: String
) : Exception(message) {
    val unauthorized: Boolean get() = status == 401
}

/**
 * 生产后台 HTTP 客户端。
 *
 * 鉴权：登录响应下发 HttpOnly 会话 Cookie + CSRF token（双提交），
 * 这里自行保存 Cookie 并在写请求带 `X-CSRF-Token`。不引入额外网络库，
 * 使用 JDK 的 HttpURLConnection，便于离线构建。
 */
class ApiClient(
    private val store: SessionStore,
    baseUrl: String = BuildConfig.API_BASE_URL
) {

    private val json = Json {
        ignoreUnknownKeys = true
        encodeDefaults = true
    }

    private val baseUrl: String = baseUrl.trimEnd('/')

    /* ---------- 鉴权 ---------- */

    suspend fun login(username: String, password: String): LoginResponse =
        withContext(Dispatchers.IO) {
            val body = json.encodeToString(LoginRequest.serializer(), LoginRequest(username, password))
            val text = execute("POST", "/api/v1/auth/login", body, withCsrf = false)
            val response = json.decodeFromString(LoginResponse.serializer(), text)
            store.saveLogin(
                username = username,
                cookies = store.cookies,
                csrf = response.csrfToken,
                userJson = json.encodeToString(UserView.serializer(), response.user)
            )
            response
        }

    suspend fun me(): UserView = withContext(Dispatchers.IO) {
        val text = execute("GET", "/api/v1/auth/me", null, withCsrf = false)
        json.decodeFromString(MeResponse.serializer(), text).user
    }

    suspend fun logout() = withContext(Dispatchers.IO) {
        try {
            execute("POST", "/api/v1/auth/logout", null, withCsrf = true)
        } finally {
            store.clearSession()
        }
    }

    /** 只校验当前账号密码，不建会话；作废/删除前的前端口令门用。 */
    suspend fun verifyPassword(password: String): Unit = withContext(Dispatchers.IO) {
        execute(
            "POST",
            "/api/v1/auth/verify-password",
            json.encodeToString(PasswordRequest.serializer(), PasswordRequest(password)),
            withCsrf = true
        )
        Unit
    }

    /* ---------- 基础资料 ---------- */

    suspend fun dashboard(warehouseId: Long? = null): DashboardSummary {
        val query = if (warehouseId != null && warehouseId > 0) {
            "/api/v1/dashboard/summary?warehouseId=$warehouseId"
        } else {
            "/api/v1/dashboard/summary"
        }
        return get(query)
    }

    suspend fun customers(): List<Customer> =
        get<Page<Customer>>("/api/v1/customers?page=1&pageSize=100").items

    suspend fun products(): List<Product> =
        get<Page<Product>>("/api/v1/products?page=1&pageSize=100").items

    suspend fun warehouses(): List<Warehouse> =
        get<Page<Warehouse>>("/api/v1/warehouses?page=1&pageSize=100").items

    suspend fun rates(customerId: Long): List<CustomerRate> =
        get("/api/v1/customers/$customerId/rates")

    suspend fun slots(warehouseId: Long): List<Slot> =
        get("/api/v1/warehouses/$warehouseId/slots")

    /** 按库位查询当前持有；已扣 confirmed 出库，不再从 /stock 反推。 */
    suspend fun slotHoldings(warehouseId: Long): SlotHoldingResponse =
        get("/api/v1/slots/holdings?warehouseId=$warehouseId")

    suspend fun marks(customerId: Long): List<Mark> =
        get<Page<Mark>>("/api/v1/marks?customerId=$customerId&pageSize=100").items

    suspend fun fees(customerId: Long, unpaidOnly: Boolean = false): List<Fee> {
        val paid = if (unpaidOnly) "&paid=0" else ""
        return get<Page<Fee>>("/api/v1/fees?customerId=$customerId$paid&pageSize=100").items
    }

    suspend fun createFee(request: CreateFeeRequest): Fee =
        post("/api/v1/fees", json.encodeToString(CreateFeeRequest.serializer(), request))

    suspend fun inboundList(warehouseId: Long?, pageSize: Int = 20): List<Batch> {
        val query = buildString {
            append("/api/v1/inbound?page=1&pageSize=").append(pageSize)
            if (warehouseId != null && warehouseId > 0) append("&warehouseId=").append(warehouseId)
        }
        return get<Page<Batch>>(query).items
    }

    suspend fun outboundList(warehouseId: Long?, outAt: String, pageSize: Int = 30): List<Outbound> {
        val query = buildString {
            append("/api/v1/outbound?page=1&pageSize=").append(pageSize)
            if (warehouseId != null && warehouseId > 0) append("&warehouseId=").append(warehouseId)
            append("&from=").append(outAt).append("&to=").append(outAt)
        }
        return get<Page<Outbound>>(query).items
    }

    suspend fun updateBatch(id: Long, request: UpdateBatchRequest): Batch =
        patch("/api/v1/batches/$id", json.encodeToString(UpdateBatchRequest.serializer(), request))

    /** 删除入库单（管理员密码二次确认），删除后库位占用由后台释放。 */
    suspend fun deleteBatch(id: Long, password: String) {
        withContext(Dispatchers.IO) {
            execute(
                "DELETE",
                "/api/v1/batches/$id",
                json.encodeToString(PasswordRequest.serializer(), PasswordRequest(password)),
                withCsrf = true
            )
        }
    }

    suspend fun voidBatch(id: Long, password: String): Batch =        post(
            "/api/v1/batches/$id/void",
            json.encodeToString(PasswordRequest.serializer(), PasswordRequest(password))
        )

    suspend fun voidOutbound(id: Long, password: String): Outbound =
        post(
            "/api/v1/outbound/$id/void",
            json.encodeToString(PasswordRequest.serializer(), PasswordRequest(password))
        )

    suspend fun stocktakes(): List<Stocktake> =
        get<Page<Stocktake>>("/api/v1/stocktakes?page=1&pageSize=20").items

    suspend fun stocktake(id: Long): StocktakeDetail = get("/api/v1/stocktakes/$id")

    suspend fun createStocktake(warehouseId: Long, note: String?): StocktakeDetail =
        post(
            "/api/v1/stocktakes",
            json.encodeToString(
                CreateStocktakeRequest.serializer(),
                CreateStocktakeRequest(warehouseId, note, java.util.UUID.randomUUID().toString())
            )
        )

    /** 提交实盘：只落差异，进入待审核；未盘项需显式确认。 */
    suspend fun submitStocktake(
        id: Long,
        items: List<StocktakeCountRequest>,
        confirmUncounted: Boolean
    ): StocktakeDetail =
        post(
            "/api/v1/stocktakes/$id/submit",
            json.encodeToString(
                SubmitStocktakeRequest.serializer(),
                SubmitStocktakeRequest(items, confirmUncounted)
            )
        )

    /* ---------- 库存与单据 ---------- */

    suspend fun stock(
        warehouseId: Long?,
        customerId: Long? = null,
        keyword: String = "",
        pageSize: Int = 100
    ): StockResponse {
        val query = buildString {
            append("/api/v1/stock?page=1&pageSize=").append(pageSize)
            if (warehouseId != null && warehouseId > 0) append("&warehouseId=").append(warehouseId)
            if (customerId != null && customerId > 0) append("&customerId=").append(customerId)
            if (keyword.isNotBlank()) append("&keyword=").append(enc(keyword.trim()))
        }
        return get(query)
    }

    suspend fun createInbound(request: InboundRequest): Batch =
        post("/api/v1/inbound", json.encodeToString(InboundRequest.serializer(), request))

    suspend fun createOutbound(request: OutboundRequest): Outbound =
        post("/api/v1/outbound", json.encodeToString(OutboundRequest.serializer(), request))

    /* ---------- 内部 ---------- */

    private suspend inline fun <reified T> get(path: String): T = withContext(Dispatchers.IO) {
        val text = execute("GET", path, null, withCsrf = false)
        json.decodeFromString(text)
    }

    private suspend inline fun <reified T> post(path: String, body: String): T =
        withContext(Dispatchers.IO) {
            val text = execute("POST", path, body, withCsrf = true)
            json.decodeFromString(text)
        }

    private suspend inline fun <reified T> patch(path: String, body: String): T =
        withContext(Dispatchers.IO) {
            val text = execute("PATCH", path, body, withCsrf = true)
            json.decodeFromString(text)
        }

    private fun execute(
        method: String,
        path: String,
        body: String?,
        withCsrf: Boolean
    ): String {
        val conn = (URL(baseUrl + path).openConnection() as HttpURLConnection).apply {
            requestMethod = method
            connectTimeout = 12_000
            readTimeout = 25_000
            instanceFollowRedirects = false
            setRequestProperty("Accept", "application/json")
            setRequestProperty("User-Agent", "HuarongWms-Android/1.4.1")
            if (store.cookies.isNotEmpty()) setRequestProperty("Cookie", store.cookies)
            if (withCsrf && store.csrfToken.isNotEmpty()) {
                setRequestProperty("X-CSRF-Token", store.csrfToken)
            }
            if (body != null) {
                doOutput = true
                setRequestProperty("Content-Type", "application/json; charset=utf-8")
            }
        }
        try {
            if (body != null) {
                conn.outputStream.use { it.write(body.toByteArray(Charsets.UTF_8)) }
            }
            val status = conn.responseCode
            captureCookies(conn)
            val stream = if (status in 200..299) conn.inputStream else conn.errorStream
            val text = stream?.bufferedReader(Charsets.UTF_8)?.use { it.readText() }.orEmpty()
            if (status !in 200..299) {
                val parsed = runCatching {
                    json.decodeFromString(ApiErrorBody.serializer(), text)
                }.getOrNull()
                throw ApiException(
                    status = status,
                    code = parsed?.code.orEmpty(),
                    message = parsed?.message?.takeIf { it.isNotBlank() }
                        ?: "操作失败，请稍后重试"
                )
            }
            return text
        } catch (e: ApiException) {
            throw e
        } catch (e: Exception) {
            throw ApiException(0, "NETWORK", "网络连接失败，请检查网络")
        } finally {
            conn.disconnect()
        }
    }

    private fun captureCookies(conn: HttpURLConnection) {
        val jar = linkedMapOf<String, String>()
        store.cookies.split(';').forEach { part ->
            val pair = part.trim().split('=', limit = 2)
            if (pair.size == 2 && pair[0].isNotEmpty()) jar[pair[0]] = pair[1]
        }
        conn.headerFields.forEach { (key, values) ->
            if (key != null && key.equals("Set-Cookie", ignoreCase = true)) {
                values.orEmpty().forEach { raw ->
                    val pair = raw.substringBefore(';').split('=', limit = 2)
                    if (pair.size == 2 && pair[0].isNotBlank()) {
                        if (pair[1].isEmpty()) jar.remove(pair[0]) else jar[pair[0]] = pair[1]
                    }
                }
            }
        }
        store.cookies = jar.entries.joinToString("; ") { "${it.key}=${it.value}" }
    }

    private fun enc(value: String): String = URLEncoder.encode(value, "UTF-8")
}
