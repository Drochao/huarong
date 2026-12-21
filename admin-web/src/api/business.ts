import { api } from './http'

// ---------- 通用 ----------

export interface Page<T> {
  items: T[]
  total: number
  page: number
  pageSize: number
}

type QueryValue = string | number | boolean | null | undefined

function query(params: Record<string, QueryValue>): string {
  const parts: string[] = []
  for (const [key, value] of Object.entries(params)) {
    if (value === undefined || value === null || value === '') continue
    parts.push(`${encodeURIComponent(key)}=${encodeURIComponent(String(value))}`)
  }
  return parts.length > 0 ? `?${parts.join('&')}` : ''
}

function send<T>(path: string, method: 'POST' | 'PATCH', body: unknown): Promise<T> {
  return api<T>(path, { method, body: JSON.stringify(body) })
}

// ---------- 看板 ----------

export interface DashboardCustomer {
  customerId: number
  customerName: string
  batches: number
  boxes: number
  volumeCbm: number
  share: number
}

export interface DashboardSummary {
  inStockBatches: number
  inStockBoxes: number
  inStockCbm: number
  todayOutbound: number
  lockedStocktakes: number
  unpaidFees: number
  totalCustomers: number
  customers: DashboardCustomer[]
}

export function getDashboardSummary(): Promise<DashboardSummary> {
  return api<DashboardSummary>('/api/v1/dashboard/summary')
}

// ---------- 客户与费率 ----------

export interface Customer {
  id: number
  code: string
  name: string
  alias: string
  contact: string
  phone: string
  status: string
  createdAt: string
  updatedAt: string
}

export interface CustomerInput {
  code: string
  name: string
  alias?: string
  contact?: string
  phone?: string
}

export interface CustomerPatch {
  name?: string
  alias?: string
  contact?: string
  phone?: string
  status?: string
}

export interface CustomerRate {
  id: number
  customerId: number
  name: string
  unitPrice: number
  freeDays: number
  billingUnit: string
  isDefault: number
  status: string
  createdAt: string
}

export interface RateInput {
  name: string
  unitPrice: number
  freeDays: number
  billingUnit: string
  isDefault?: boolean
}

export type RatePatch = Partial<RateInput> & { status?: string }

export function listCustomers(params: { page?: number; pageSize?: number; keyword?: string }): Promise<Page<Customer>> {
  return api<Page<Customer>>(`/api/v1/customers${query({ ...params })}`)
}

export function createCustomer(payload: CustomerInput): Promise<Customer> {
  return send<Customer>('/api/v1/customers', 'POST', payload)
}

export function updateCustomer(id: number, payload: CustomerPatch): Promise<Customer> {
  return send<Customer>(`/api/v1/customers/${id}`, 'PATCH', payload)
}

export function listCustomerRates(customerId: number): Promise<CustomerRate[]> {
  return api<CustomerRate[]>(`/api/v1/customers/${customerId}/rates`)
}

export function createCustomerRate(customerId: number, payload: RateInput): Promise<CustomerRate> {
  return send<CustomerRate>(`/api/v1/customers/${customerId}/rates`, 'POST', payload)
}

export function updateCustomerRate(
  customerId: number,
  rateId: number,
  payload: RatePatch
): Promise<CustomerRate> {
  return send<CustomerRate>(`/api/v1/customers/${customerId}/rates/${rateId}`, 'PATCH', payload)
}

// ---------- 品名 ----------

export interface Product {
  id: number
  code: string
  name: string
  spec: string
  density: number
  billingUnit: string
  status: string
  createdAt: string
  updatedAt: string
}

export interface ProductInput {
  code: string
  name: string
  spec?: string
  density?: number
  billingUnit?: string
}

export interface ProductPatch {
  name?: string
  spec?: string
  density?: number
  billingUnit?: string
  status?: string
}

export function listProducts(params: { page?: number; pageSize?: number; keyword?: string }): Promise<Page<Product>> {
  return api<Page<Product>>(`/api/v1/products${query({ ...params })}`)
}

export function createProduct(payload: ProductInput): Promise<Product> {
  return send<Product>('/api/v1/products', 'POST', payload)
}

export function updateProduct(id: number, payload: ProductPatch): Promise<Product> {
  return send<Product>(`/api/v1/products/${id}`, 'PATCH', payload)
}

// ---------- 仓库与库位 ----------

export interface Warehouse {
  id: number
  code: string
  name: string
  address: string
  status: string
  createdAt: string
  slotCount: number
  remainingSlots: number
  availableCbm: number
}

export interface WarehouseInput {
  code: string
  name: string
  address?: string
}

export type WarehousePatch = Partial<WarehouseInput> & { status?: string }

export interface Slot {
  id: number
  warehouseId: number
  warehouseCode: string
  warehouseName: string
  code: string
  capacityCbm: number
  maxWeightTon: number
  usedCbm: number
  usedWeightTon: number
  status: string
}

export interface SlotInput {
  code: string
  capacityCbm: number
  maxWeightTon: number
}

export interface SlotPatch {
  capacityCbm?: number
  maxWeightTon?: number
  status?: string
}

export function listWarehouses(params: { page?: number; pageSize?: number; keyword?: string } = {}): Promise<Page<Warehouse>> {
  return api<Page<Warehouse>>(`/api/v1/warehouses${query({ ...params })}`)
}

export function createWarehouse(payload: WarehouseInput): Promise<Warehouse> {
  return send<Warehouse>('/api/v1/warehouses', 'POST', payload)
}

export function updateWarehouse(id: number, payload: WarehousePatch): Promise<Warehouse> {
  return send<Warehouse>(`/api/v1/warehouses/${id}`, 'PATCH', payload)
}

export function listWarehouseSlots(warehouseId: number): Promise<Slot[]> {
  return api<Slot[]>(`/api/v1/warehouses/${warehouseId}/slots`)
}

export function createSlot(warehouseId: number, payload: SlotInput): Promise<Slot> {
  return send<Slot>(`/api/v1/warehouses/${warehouseId}/slots`, 'POST', payload)
}

export function updateSlot(id: number, payload: SlotPatch): Promise<Slot> {
  return send<Slot>(`/api/v1/slots/${id}`, 'PATCH', payload)
}

// ---------- 设备绑定 ----------

export interface Device {
  id: number
  deviceNo: string
  warehouseId: number | null
  warehouseName: string | null
  status: string
  boundAt: string | null
  createdAt: string
}

export interface DeviceInput {
  deviceNo: string
  warehouseId?: number | null
}

export interface DevicePatch {
  warehouseId?: number | null
  status?: string
}

export function listDevices(params: { page?: number; pageSize?: number; keyword?: string }): Promise<Page<Device>> {
  return api<Page<Device>>(`/api/v1/devices${query({ ...params })}`)
}

export function createDevice(payload: DeviceInput): Promise<Device> {
  return send<Device>('/api/v1/devices', 'POST', payload)
}

export function updateDevice(id: number, payload: DevicePatch): Promise<Device> {
  return send<Device>(`/api/v1/devices/${id}`, 'PATCH', payload)
}

// ---------- 出入库 ----------

export interface Batch {
  id: number
  batchNo: string
  customerId: number
  customerName: string
  productId: number
  productName: string
  warehouseId: number
  warehouseCode: string
  slotId: number
  slotCode: string
  containerNo: string
  markNo: string
  markId: number | null
  salespersonId: number | null
  salespersonName: string | null
  rateId: number | null
  billingUnit: string
  unitPrice: number
  freeDays: number
  boxes: number
  volumeCbm: number
  weightTon: number
  remainingBoxes: number
  remainingCbm: number
  remainingWeightTon: number
  /** 所属入库单；历史批次可能为空。 */
  inboundId?: number | null
  status: string
  slotOver: number
  inboundAt: string
  createdAt: string
  updatedAt: string
}

export interface InboundInput {
  customerId: number
  productId: number
  warehouseId: number
  slotId?: number | null
  containerNo?: string
  markNo?: string
  markId?: number | null
  salespersonId?: number | null
  rateId?: number | null
  boxes: number
  volumeCbm?: number
  weightTon?: number
  inboundAt?: string
  clientRequestId?: string
}

export interface InboundListParams {
  page?: number
  pageSize?: number
  customerId?: number
  warehouseId?: number
  markId?: number
  salespersonId?: number
  keyword?: string
  status?: string
}

export interface Outbound {
  id: number
  outNo: string
  batchId: number
  batchNo: string
  customerId: number
  customerName: string
  productId: number
  productName: string
  warehouseId: number
  warehouseCode: string
  slotId: number
  slotCode: string
  boxes: number
  volumeCbm: number
  weightTon: number
  rent: number
  isPartial: number
  chargeDays: number
  days: number
  status: string
  outAt: string
  createdAt: string
  voidedAt: string | null
}

export interface OutboundInput {
  batchId: number
  boxes?: number
  volumeCbm?: number
  outAt?: string
  clientRequestId?: string
}

export interface OutboundListParams {
  page?: number
  pageSize?: number
  customerId?: number
  batchId?: number
  keyword?: string
  from?: string
  to?: string
}

export function listInbound(params: InboundListParams): Promise<Page<Batch>> {
  return api<Page<Batch>>(`/api/v1/inbound${query({ ...params })}`)
}

export function createInbound(payload: InboundInput): Promise<Batch> {
  return send<Batch>('/api/v1/inbound', 'POST', payload)
}

export function listOutbound(params: OutboundListParams): Promise<Page<Outbound>> {
  return api<Page<Outbound>>(`/api/v1/outbound${query({ ...params })}`)
}

export function createOutbound(payload: OutboundInput): Promise<Outbound> {
  return send<Outbound>('/api/v1/outbound', 'POST', payload)
}

export function updateBatch(id: number, payload: { containerNo?: string; markNo?: string }): Promise<Batch> {
  return send<Batch>(`/api/v1/batches/${id}`, 'PATCH', payload)
}

export function voidBatch(id: number, password: string): Promise<Batch> {
  return send<Batch>(`/api/v1/batches/${id}/void`, 'POST', { password })
}

export function voidOutbound(id: number, password: string): Promise<Outbound> {
  return send<Outbound>(`/api/v1/outbound/${id}/void`, 'POST', { password })
}

// ---------- 库存与盘点 ----------

export interface StockRow {
  id: number
  batchNo: string
  customerId: number
  customerName: string
  productId: number
  productName: string
  warehouseId: number
  warehouseCode: string
  slotId: number
  slotCode: string
  containerNo: string
  markNo: string
  markId: number | null
  salespersonId: number | null
  salespersonName: string | null
  remainingBoxes: number
  remainingCbm: number
  remainingWeightTon: number
  unitPrice: number
  freeDays: number
  billingUnit: string
  inboundAt: string
}

export interface StockSummary {
  totalBoxes: number
  totalCbm: number
  totalWeightTon: number
  batches: number
}

export interface StockResponse extends Page<StockRow> {
  summary: StockSummary
}

export interface StockParams {
  page?: number
  pageSize?: number
  customerId?: number
  productId?: number
  warehouseId?: number
  slotId?: number
  markId?: number
  salespersonId?: number
  keyword?: string
}

export function listStock(params: StockParams): Promise<StockResponse> {
  return api<StockResponse>(`/api/v1/stock${query({ ...params })}`)
}

export interface Stocktake {
  id: number
  stocktakeNo: string
  warehouseId: number
  warehouseName: string
  /** locked 盘点中 / submitted 待审核 / approved 已通过 / rejected 已驳回 / void 已作废 */
  status: string
  note: string
  lockedAt: string
  finishedAt: string | null
  submittedAt: string | null
  reviewedAt: string | null
  reviewedBy: string
  reviewNote: string
  createdAt: string
  itemCount: number
  countedCount: number
  uncountedCount: number
  /** 已盘明细的差异合计（实盘 - 账面）；列表直接展示差多少。 */
  diffBoxes: number
  diffCbm: number
}

export interface StocktakeItem {
  id: number
  batchId: number
  batchNo: string
  productName: string
  containerNo: string
  slotId: number | null
  slotCode: string
  actualSlotId: number | null
  actualSlotCode: string
  result: string
  note: string
  bookBoxes: number
  actualBoxes: number
  diffBoxes: number
  bookCbm: number
  actualCbm: number
  diffCbm: number
  /** 1 = 已盘，0 = 未盘（审核时跳过） */
  counted: number
}

export interface StockAdjustment {
  id: number
  stocktakeId: number
  stocktakeNo: string
  itemId: number
  batchId: number
  batchNo: string
  slotId: number | null
  slotCode: string
  beforeBoxes: number
  afterBoxes: number
  beforeCbm: number
  afterCbm: number
  beforeWeightTon: number
  afterWeightTon: number
  reason: string
  operator: string
  createdAt: string
}

export interface StocktakeDetail extends Stocktake {
  items: StocktakeItem[]
  adjustments: StockAdjustment[]
}

export interface StocktakeCount {
  batchId: number
  actualBoxes: number
  actualCbm?: number
  actualSlotId?: number
  result?: string
  note?: string
}

export function listStocktakes(params: {
  page?: number
  pageSize?: number
  keyword?: string
  status?: string
}): Promise<Page<Stocktake>> {
  return api<Page<Stocktake>>(`/api/v1/stocktakes${query({ ...params })}`)
}

export function createStocktake(payload: {
  warehouseId: number
  note?: string
  clientRequestId?: string
}): Promise<StocktakeDetail> {
  return send<StocktakeDetail>('/api/v1/stocktakes', 'POST', payload)
}

export function getStocktake(id: number): Promise<StocktakeDetail> {
  return api<StocktakeDetail>(`/api/v1/stocktakes/${id}`)
}

/** 提交实盘：只落差异，进入待审核；未盘项需 confirmUncounted 显式确认。 */
export function submitStocktake(
  id: number,
  items: StocktakeCount[],
  confirmUncounted = false
): Promise<StocktakeDetail> {
  return send<StocktakeDetail>(`/api/v1/stocktakes/${id}/submit`, 'POST', {
    items,
    confirmUncounted
  })
}

/** 审核通过：按差异调整批次余量与库位占用，写调账流水。仅管理员。 */
export function approveStocktake(id: number, note?: string): Promise<StocktakeDetail> {
  return send<StocktakeDetail>(`/api/v1/stocktakes/${id}/approve`, 'POST', { note })
}

/** 驳回：只改状态，不动库存。仅管理员。 */
export function rejectStocktake(id: number, note: string): Promise<StocktakeDetail> {
  return send<StocktakeDetail>(`/api/v1/stocktakes/${id}/reject`, 'POST', { note })
}

export function voidStocktake(id: number): Promise<StocktakeDetail> {
  return send<StocktakeDetail>(`/api/v1/stocktakes/${id}/void`, 'POST', {})
}

// ---------- 入库单 ----------

export interface InboundOrder {
  id: number
  inboundNo: string
  customerId: number
  customerName: string
  warehouseId: number
  warehouseCode: string
  inboundAt: string
  status: string
  source: string
  deviceCode: string
  note: string
  createdAt: string
  updatedAt: string
  batchCount: number
  boxes: number
  volumeCbm: number
  feeCount: number
  feeTotal: number
  /** 引用本单批次但未挂到本单的入库杂费条数。 */
  unlinkedFeeCount: number
}

export interface InboundOrderFee {
  id: number
  feeNo: string
  category: string
  item: string
  amount: number
  paid: number
  paidAmount: number
  feeDate: string
  refNo: string
  note: string
  inboundId: number | null
  createdAt: string
}

export interface InboundOrderDetail extends InboundOrder {
  batches: Batch[]
  fees: InboundOrderFee[]
}

export function listInboundOrders(params: {
  page?: number
  pageSize?: number
  keyword?: string
  customerId?: number
  warehouseId?: number
  status?: string
}): Promise<Page<InboundOrder>> {
  return api<Page<InboundOrder>>(`/api/v1/inbound-orders${query({ ...params })}`)
}

export function getInboundOrder(id: number): Promise<InboundOrderDetail> {
  return api<InboundOrderDetail>(`/api/v1/inbound-orders/${id}`)
}

// ---------- 库位持有 ----------

export interface SlotHolding {
  slotId: number | null
  slotCode: string
  batchId: number
  batchNo: string
  customerId: number
  customerName: string
  productName: string
  containerNo: string
  markNo: string
  boxes: number
  volumeCbm: number
  weightTon: number
  inboundAt: string
}

export interface SlotHoldingTotals {
  boxes: number
  volumeCbm: number
  weightTon: number
  batches: number
}

export interface SlotHoldingResponse {
  warehouseId: number | null
  items: SlotHolding[]
  totals: SlotHoldingTotals
}

export function listSlotHoldings(params: {
  warehouseId?: number
  slotId?: number
  pending?: boolean
}): Promise<SlotHoldingResponse> {
  return api<SlotHoldingResponse>(`/api/v1/slots/holdings${query({ ...params })}`)
}

// ---------- 对账与杂费 ----------

export interface Fee {
  id: number
  feeNo: string
  customerId: number
  customerName: string
  category: string
  item: string
  amount: number
  paid: number
  paidAmount: number
  direction: string
  supplier: string
  feeDate: string
  refNo: string
  note: string
  createdAt: string
  settleRef: string | null
  settleDate: string | null
  /** 挂到具体出库单时计入该单「本单杂费」。 */
  outboundId: number | null
}

export interface FeeInput {
  customerId: number
  category: string
  item: string
  amount: number
  direction?: string
  supplier?: string
  feeDate: string
  note?: string
  outboundId?: number | null
  clientRequestId?: string
}

export interface FeePatch {
  item?: string
  amount?: number
  paid?: boolean
  direction?: string
  supplier?: string
  note?: string
}

export interface ReconCustomer {
  customerId: number
  customerName: string
  outboundRent: number
  feeTotal: number
  feeUnpaid: number
  feePayable: number
  feePayableUnpaid: number
  pendingRent: number
  total: number
}

export interface ReconSummary {
  month: string
  customers: ReconCustomer[]
}

/** 出库明细一行：系统仓租按费率与免租规则算出，结算金额可一口价覆盖。 */
export interface ReconLine {
  outboundId: number
  outNo: string
  batchId: number
  batchNo: string
  productName: string
  customerId: number
  customerName: string
  warehouseCode: string
  rateName: string
  outAt: string
  days: number
  chargeDays: number
  freeDays: number
  volumeCbm: number
  systemRent: number
  settleAmount: number
  diff: number
  feeTotal: number
  feeUnpaid: number
  receivedAmount: number
  receivedAt: string | null
  settled: boolean
  overrideAmount: number | null
  overrideReason: string
  overrideBy: string
  overrideAt: string | null
  status: string
}

export interface ReconLineTotals {
  count: number
  volumeCbm: number
  systemRent: number
  settleAmount: number
  diff: number
  feeTotal: number
  feeUnpaid: number
  receivedAmount: number
  unreceived: number
}

export interface ReconLineList {
  month: string
  lines: ReconLine[]
  totals: ReconLineTotals
}

export function getReconLines(params: { month: string; customerId?: number }): Promise<ReconLineList> {
  return api<ReconLineList>(`/api/v1/recon/lines${query({ ...params })}`)
}

/** 批次父行：金额由同一组出库单逐笔加总，不作批次级重新计价。 */
export interface ReconBatch {
  batchId: number
  batchNo: string
  productName: string
  containerNo: string
  markNo: string
  customerId: number
  customerName: string
  warehouseCode: string
  rateName: string
  inboundAt: string
  freeDays: number
  outboundCount: number
  voidCount: number
  firstOutAt: string
  lastOutAt: string
  volumeCbm: number
  systemRent: number
  settleAmount: number
  diff: number
  feeTotal: number
  feeUnpaid: number
  receivedAmount: number
  unreceived: number
  remainingCbm: number
  remainingBoxes: number
  pendingRent: number
  lines: ReconLine[]
}

export interface ReconBatchTotals {
  batchCount: number
  outboundCount: number
  voidCount: number
  volumeCbm: number
  systemRent: number
  settleAmount: number
  diff: number
  feeTotal: number
  feeUnpaid: number
  receivedAmount: number
  unreceived: number
  pendingRent: number
}

export interface ReconBatchList {
  month: string
  batches: ReconBatch[]
  totals: ReconBatchTotals
}

export function getReconBatches(params: {
  month: string
  customerId?: number
}): Promise<ReconBatchList> {
  return api<ReconBatchList>(`/api/v1/recon/batches${query({ ...params })}`)
}

export function setSettleOverride(
  outboundId: number,
  payload: { amount: number | null; reason?: string; clientRequestId?: string }
): Promise<ReconLine> {
  return send<ReconLine>(`/api/v1/recon/lines/${outboundId}/settle`, 'PATCH', payload)
}

export function markReceipt(
  outboundId: number,
  payload: { amount?: number; clientRequestId?: string }
): Promise<ReconLine> {
  return send<ReconLine>(`/api/v1/recon/lines/${outboundId}/receipt`, 'POST', payload)
}

export function reverseReceipt(outboundId: number): Promise<ReconLine> {
  return api<ReconLine>(`/api/v1/recon/lines/${outboundId}/receipt`, { method: 'DELETE' })
}

export interface FeeListParams {
  page?: number
  pageSize?: number
  customerId?: number
  month?: string
  paid?: number
  direction?: string
  keyword?: string
}

export function getReconSummary(month: string): Promise<ReconSummary> {
  return api<ReconSummary>(`/api/v1/recon/summary${query({ month })}`)
}

export function listFees(params: FeeListParams): Promise<Page<Fee>> {
  return api<Page<Fee>>(`/api/v1/fees${query({ ...params })}`)
}

export function createFee(payload: FeeInput): Promise<Fee> {
  return send<Fee>('/api/v1/fees', 'POST', payload)
}

export function updateFee(id: number, payload: FeePatch): Promise<Fee> {
  return send<Fee>(`/api/v1/fees/${id}`, 'PATCH', payload)
}

export function adjustFee(id: number, payload: { amount: number; reason: string }): Promise<Fee> {
  return send<Fee>(`/api/v1/fees/${id}/adjust`, 'POST', payload)
}

export function settleFee(
  id: number,
  payload: { amount: number; note?: string; clientRequestId?: string }
): Promise<Fee> {
  return send<Fee>(`/api/v1/fees/${id}/settle`, 'POST', payload)
}

// ---------- 业务员与唛头 ----------

export interface Salesperson {
  id: number
  code: string
  name: string
  phone: string
  status: string
  note: string
  createdAt: string
  updatedAt: string
  markCount: number
  stockBatches: number
  stockCbm: number
}

export interface SalespersonInput {
  name: string
  phone?: string
  note?: string
  status?: string
  clientRequestId?: string
}

export type SalespersonPatch = Partial<Omit<SalespersonInput, 'clientRequestId'>>

export interface Mark {
  id: number
  shortCode: string
  customerId: number
  customerName: string
  salespersonId: number | null
  salespersonName: string | null
  markText: string
  usageNote: string
  containerNo: string
  status: string
  createdAt: string
  updatedAt: string
  batchCount: number
  stockBoxes: number
  stockCbm: number
  estimatedRent: number
}

export interface MarkInput {
  shortCode: string
  customerId: number
  salespersonId?: number | null
  markText: string
  usageNote?: string
  containerNo?: string
  status?: string
  clientRequestId?: string
}

export type MarkPatch = Partial<Omit<MarkInput, 'clientRequestId'>>

export function listSalespersons(params: {
  page?: number
  pageSize?: number
  keyword?: string
  status?: string
}): Promise<Page<Salesperson>> {
  return api<Page<Salesperson>>(`/api/v1/salespersons${query({ ...params })}`)
}

export function createSalesperson(payload: SalespersonInput): Promise<Salesperson> {
  return send<Salesperson>('/api/v1/salespersons', 'POST', payload)
}

export function updateSalesperson(id: number, payload: SalespersonPatch): Promise<Salesperson> {
  return send<Salesperson>(`/api/v1/salespersons/${id}`, 'PATCH', payload)
}

export function listMarks(params: {
  page?: number
  pageSize?: number
  customerId?: number
  salespersonId?: number
  status?: string
  keyword?: string
} = {}): Promise<Page<Mark>> {
  return api<Page<Mark>>(`/api/v1/marks${query({ ...params })}`)
}

export function createMark(payload: MarkInput): Promise<Mark> {
  return send<Mark>('/api/v1/marks', 'POST', payload)
}

export function updateMark(id: number, payload: MarkPatch): Promise<Mark> {
  return send<Mark>(`/api/v1/marks/${id}`, 'PATCH', payload)
}

// ---------- 转仓 ----------

export interface Transfer {
  id: number
  transferNo: string
  transferDate: string
  customerId: number
  customerName: string
  sourceBatchId: number
  sourceBatchNo: string
  sourceWarehouseId: number
  sourceWarehouseCode: string
  sourceSlotId: number
  sourceSlotCode: string
  targetWarehouseId: number
  targetWarehouseCode: string
  targetSlotId: number | null
  targetSlotCode: string | null
  targetBatchId: number | null
  targetBatchNo: string | null
  containerNo: string
  markNo: string
  boxes: number
  volumeCbm: number
  weightTon: number
  isPartial: number
  status: string
  slotOver: number
  note: string
  createdAt: string
  confirmedAt: string | null
  revertedAt: string | null
  revertedBy: string | null
  revertReason: string
  reverseOfId: number | null
}

export interface TransferInput {
  sourceBatchId: number
  targetWarehouseId: number
  targetSlotId?: number | null
  boxes?: number
  volumeCbm?: number
  transferDate?: string
  note?: string
  clientRequestId?: string
}

export function listTransfers(params: {
  page?: number
  pageSize?: number
  customerId?: number
  status?: string
  keyword?: string
} = {}): Promise<Page<Transfer>> {
  return api<Page<Transfer>>(`/api/v1/transfers${query({ ...params })}`)
}

export function createTransfer(payload: TransferInput): Promise<Transfer> {
  return send<Transfer>('/api/v1/transfers', 'POST', payload)
}

export function confirmTransfer(id: number): Promise<Transfer> {
  return send<Transfer>(`/api/v1/transfers/${id}/confirm`, 'POST', {})
}

export function cancelTransfer(id: number): Promise<Transfer> {
  return send<Transfer>(`/api/v1/transfers/${id}/cancel`, 'POST', {})
}

export function revertTransfer(
  id: number,
  payload: { reason?: string; clientRequestId?: string }
): Promise<Transfer> {
  return send<Transfer>(`/api/v1/transfers/${id}/revert`, 'POST', payload)
}

// ---------- 报表与结算单 ----------

export interface ReportRow {
  type: string
  no: string
  date: string
  customerId: number
  customerName: string
  productId: number
  productName: string
  containerNo: string
  boxes: number
  volumeCbm: number
  weightTon: number
  amount: number
  status: string
}

/** 批次级在库明细：一行一个批次，出仓量由有效出库子行聚合。 */
export interface InventoryOutbound {
  outNo: string
  outAt: string
  boxes: number
  volumeCbm: number
  chargeDays: number
  rent: number
}

export interface InventoryReportRow {
  batchId: number
  batchNo: string
  warehouseId: number
  warehouseCode: string
  warehouseName: string
  customerId: number
  customerName: string
  customerAlias: string
  productName: string
  containerNo: string
  inboundAt: string
  inBoxes: number
  inCbm: number
  lastOutAt: string | null
  outboundCount: number
  outbounds: InventoryOutbound[]
  outBoxes: number
  outCbm: number
  stockBoxes: number
  stockCbm: number
  days: number
  chargeDays: number
  freeDays: number
  rent: number
  overdue: boolean
  status: 'in' | 'out'
}

export interface InventoryReportTotals {
  count: number
  liveCount: number
  outCount: number
  overdueCount: number
  inBoxes: number
  inCbm: number
  outBoxes: number
  outCbm: number
  stockBoxes: number
  stockCbm: number
  rent: number
  liveRent: number
}

export interface InventoryWarehouseSummary {
  warehouseId: number
  warehouseCode: string
  warehouseName: string
  capacityCbm: number
  liveCount: number
  liveBoxes: number
  liveCbm: number
  liveRent: number
}

export interface InventoryCustomerSummary {
  customerId: number
  customerName: string
  liveCount: number
  liveCbm: number
  liveRent: number
}

export interface InventoryReport {
  month: string
  asOf: string
  status: string
  items: InventoryReportRow[]
  totals: InventoryReportTotals
  warehouses: InventoryWarehouseSummary[]
  customers: InventoryCustomerSummary[]
}

export interface InventoryReportParams {
  month: string
  customerId?: number
  status?: string
}

export interface ReportParams {
  page?: number
  pageSize?: number
  from?: string
  to?: string
  customerId?: number
  productId?: number
  keyword?: string
  type?: string
  sort?: string
  order?: string
}

export interface SettlementLine {
  outNo: string
  outAt: string
  batchNo: string
  productName: string
  boxes: number
  volumeCbm: number
  weightTon: number
  days: number
  chargeDays: number
  rent: number
}

export interface SettlementFee {
  feeNo: string
  feeDate: string
  item: string
  category: string
  direction: string
  supplier: string
  amount: number
  paid: number
  paidAmount: number
}

export interface Settlement {
  customerId: number
  customerName: string
  month: string
  rentTotal: number
  feeTotal: number
  payableTotal: number
  total: number
  outbounds: SettlementLine[]
  fees: SettlementFee[]
}

export function getReportDetail(params: ReportParams): Promise<Page<ReportRow>> {
  return api<Page<ReportRow>>(`/api/v1/reports/detail${query({ ...params })}`)
}

/** 批次级在库报表：账期、客户与状态分段。 */
export function getInventoryReport(params: InventoryReportParams): Promise<InventoryReport> {
  return api<InventoryReport>(`/api/v1/reports/inventory${query({ ...params })}`)
}

export function getSettlement(customerId: number, month: string): Promise<Settlement> {
  return api<Settlement>(`/api/v1/reports/settlement${query({ customerId, month })}`)
}

/** 单张出库单的账单预览数据。 */
export interface OutboundBill {
  outboundId: number
  outNo: string
  outAt: string
  batchId: number
  batchNo: string
  status: string
  customerId: number
  customerName: string
  customerAlias: string
  warehouseCode: string
  warehouseName: string
  productName: string
  containerNo: string
  markNo: string
  boxes: number
  volumeCbm: number
  weightTon: number
  days: number
  chargeDays: number
  billingUnit: string
  rateName: string
  unitPrice: number
  freeDays: number
  systemRent: number
  settleAmount: number
  diff: number
  overrideReason: string
  overrideBy: string
  overrideAt: string | null
  fees: SettlementFee[]
  feeTotal: number
  feeUnpaid: number
  payableTotal: number
  total: number
  receivedAmount: number
  unreceived: number
}

export function getOutboundBill(outboundId: number): Promise<OutboundBill> {
  return api<OutboundBill>(`/api/v1/reports/settlement${query({ outboundId })}`)
}

export interface BatchBillFee {
  outNo: string
  feeNo: string
  feeDate: string
  item: string
  category: string
  direction: string
  amount: number
  paidAmount: number
}

/** 批次账单：出库单账单的汇总视图，金额全部来自子单，不新增批次级结算实体。 */
export interface BatchBill {
  batchId: number
  batchNo: string
  customerId: number
  customerName: string
  customerAlias: string
  productName: string
  containerNo: string
  markNo: string
  warehouseCode: string
  warehouseName: string
  slotCode: string
  rateName: string
  billingUnit: string
  unitPrice: number
  freeDays: number
  inboundAt: string
  month: string
  status: string
  originalBoxes: number
  originalCbm: number
  remainingCbm: number
  remainingBoxes: number
  pendingRent: number
  outboundCount: number
  voidCount: number
  voidNos: string[]
  boxes: number
  volumeCbm: number
  systemRent: number
  settleAmount: number
  diff: number
  feeTotal: number
  feeUnpaid: number
  payableTotal: number
  total: number
  receivedAmount: number
  unreceived: number
  lines: OutboundBill[]
  fees: BatchBillFee[]
}

export function getBatchBill(batchId: number, month: string): Promise<BatchBill> {
  return api<BatchBill>(`/api/v1/reports/settlement/batch${query({ batchId, month })}`)
}

// ---------- 账号管理 ----------

export interface Account {
  id: number
  username: string
  displayName: string
  role: string
  status: string
  createdAt: string
}

export interface AccountInput {
  username: string
  displayName: string
  password: string
  role: string
}

export interface AccountPatch {
  displayName?: string
  role?: string
  status?: string
}

export function listAccounts(): Promise<Account[]> {
  return api<Account[]>('/api/v1/users')
}

export function createAccount(payload: AccountInput): Promise<Account> {
  return send<Account>('/api/v1/users', 'POST', payload)
}

export function updateAccount(id: number, payload: AccountPatch): Promise<Account> {
  return send<Account>(`/api/v1/users/${id}`, 'PATCH', payload)
}

export function resetAccountPassword(id: number, password: string): Promise<{ ok: boolean }> {
  return send<{ ok: boolean }>(`/api/v1/users/${id}/password`, 'POST', { password })
}
