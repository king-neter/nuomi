import type { DailyRawInputDto, DailyRecordDto } from '../api/business';

function getCurrentYearMonth(): string {
  const now = new Date();
  return `${now.getFullYear()}-${String(now.getMonth() + 1).padStart(2, '0')}`;
}

export const DEFAULT_BUSINESS_MONTH = getCurrentYearMonth();

export interface DailyStatusMeta {
  label: string;
  color: string;
}

export const DAILY_STATUS_META: Readonly<Record<string, DailyStatusMeta>> = Object.freeze({
  DRAFT: { label: '草稿', color: 'default' },
  PENDING_REVIEW: { label: '待审核', color: 'processing' },
  APPROVED: { label: '已通过', color: 'success' },
  REJECTED: { label: '已驳回', color: 'error' },
  LOCKED: { label: '已锁定', color: 'purple' },
});

export const DAILY_STATUS_OPTIONS = [
  { label: '全部状态', value: '' },
  { label: '草稿', value: 'DRAFT' },
  { label: '待审核', value: 'PENDING_REVIEW' },
  { label: '已通过', value: 'APPROVED' },
  { label: '已驳回', value: 'REJECTED' },
  { label: '已锁定', value: 'LOCKED' },
];

export const SOURCE_TYPE_LABELS: Readonly<Record<string, string>> = Object.freeze({
  ADMIN_WEB: '管理后台',
  MINI_PROGRAM: '微信小程序',
});

export const REVIEW_ACTION_LABELS: Readonly<Record<string, string>> = Object.freeze({
  SUBMIT: '提交审核',
  WITHDRAW: '撤回提交',
  APPROVE: '审核通过',
  REJECT: '审核驳回',
  CORRECT: '更正申请',
  LOCK: '月结锁定',
});

export function getDailyStatusMeta(status: string): DailyStatusMeta {
  return DAILY_STATUS_META[status] ?? { label: status, color: 'default' };
}

export function getSourceTypeLabel(sourceType?: string | null): string {
  if (!sourceType) {
    return '-';
  }
  return SOURCE_TYPE_LABELS[sourceType] ?? sourceType;
}

export function getReviewActionLabel(action: string): string {
  return REVIEW_ACTION_LABELS[action] ?? action;
}

export function parseDecimal(value: string | number | null | undefined): number | null {
  if (value === null || value === undefined || value === '') {
    return null;
  }
  const num = typeof value === 'number' ? value : Number(value);
  if (!Number.isFinite(num)) {
    return null;
  }
  return num;
}

export function isNegativeDecimal(value: string | number | null | undefined): boolean {
  if (value === null || value === undefined) {
    return false;
  }
  if (typeof value === 'number') {
    return Number.isFinite(value) && value < 0;
  }
  const trimmed = value.trim();
  if (!trimmed.startsWith('-')) {
    return false;
  }
  const num = Number(trimmed);
  return Number.isFinite(num) && num < 0;
}

/**
 * 将十进制字符串按千分位格式化（不经过浮点运算以保持金额精度）
 */
function formatDecimalParts(
  value: string | number | null | undefined,
  decimals: number,
  groupThousands = true,
): string | null {
  if (value === null || value === undefined || value === '') {
    return null;
  }
  const raw = typeof value === 'number' ? String(value) : value.trim();
  if (!raw) {
    return null;
  }

  // 标准十进制字符串：保留符号并精确补位
  const match = raw.match(/^([+-])?(\d+)(?:\.(\d+))?$/);
  if (!match) {
    const parsed = Number(raw);
    if (!Number.isFinite(parsed)) {
      return raw;
    }
    const fixed = parsed.toFixed(decimals);
    return formatDecimalParts(fixed, decimals, groupThousands);
  }

  const sign = match[1] === '-' ? '-' : '';
  let intPart = match[2].replace(/^0+(?=\d)/, '');
  const fracRaw = match[3] ?? '';

  // 若小数位数超过目标位数，使用数值四舍五入（仅展示用途，不参与账务计算）
  if (fracRaw.length > decimals) {
    const parsed = Number(raw);
    if (Number.isFinite(parsed)) {
      const normalized = parsed.toFixed(decimals);
      const isNegZero = normalized === `-${(0).toFixed(decimals)}`;
      return formatDecimalParts(isNegZero ? (0).toFixed(decimals) : normalized, decimals, groupThousands);
    }
  }

  const fracPart = decimals > 0 ? fracRaw.padEnd(decimals, '0').slice(0, decimals) : '';
  const isZero = /^0+$/.test(intPart) && (fracPart === '' || /^0+$/.test(fracPart));
  const finalSign = isZero ? '' : sign;

  if (groupThousands) {
    intPart = intPart.replace(/\B(?=(\d{3})+(?!\d))/g, ',');
  }

  return decimals > 0 ? `${finalSign}${intPart}.${fracPart}` : `${finalSign}${intPart}`;
}

export function formatCurrency(value: string | number | null | undefined, decimals = 2): string {
  const formatted = formatDecimalParts(value, decimals, true);
  if (formatted === null) {
    return '-';
  }
  return `¥${formatted}`;
}

export function formatPlainDecimal(
  value: string | number | null | undefined,
  decimals = 2,
): string {
  const formatted = formatDecimalParts(value, decimals, true);
  return formatted ?? '-';
}

export function formatInteger(value: string | number | null | undefined): string {
  const num = parseDecimal(value);
  if (num === null) {
    return '-';
  }
  return Math.trunc(num).toLocaleString('zh-CN');
}

export function formatPercent(value: string | number | null | undefined, decimals = 2): string {
  const num = parseDecimal(value);
  if (num === null) {
    return '-';
  }
  return `${(num * 100).toFixed(decimals)}%`;
}

export function formatShortDate(businessDate: string): string {
  const parts = businessDate.split('-');
  if (parts.length === 3) {
    return `${parts[1]}-${parts[2]}`;
  }
  return businessDate;
}

export function isValidMonth(month: string): boolean {
  return /^\d{4}-(0[1-9]|1[0-2])$/.test(month);
}

export function shiftMonth(month: string, delta: number): string {
  if (!isValidMonth(month)) {
    return DEFAULT_BUSINESS_MONTH;
  }
  const [yearStr, monthStr] = month.split('-');
  const year = Number(yearStr);
  const monthIdx = Number(monthStr) - 1;
  const total = year * 12 + monthIdx + delta;
  const nextYear = Math.floor(total / 12);
  const nextMonth = (total % 12 + 12) % 12 + 1;
  return `${String(nextYear).padStart(4, '0')}-${String(nextMonth).padStart(2, '0')}`;
}

export function getDefaultBusinessDateForMonth(month: string): string {
  const now = new Date();
  const currentMonth = `${now.getFullYear()}-${String(now.getMonth() + 1).padStart(2, '0')}`;
  if (month === currentMonth) {
    return `${currentMonth}-${String(now.getDate()).padStart(2, '0')}`;
  }
  return `${month}-01`;
}

export interface DailyAnomaly {
  field: 'netFeeCash' | 'cashShouldDeposit';
  label: string;
  value: string;
}

export function getDailyAnomalies(record: DailyRecordDto): DailyAnomaly[] {
  const anomalies: DailyAnomaly[] = [];
  if (isNegativeDecimal(record.input.netFeeCash)) {
    anomalies.push({
      field: 'netFeeCash',
      label: `线下现金网费为负（${formatCurrency(record.input.netFeeCash)}）`,
      value: record.input.netFeeCash,
    });
  }
  if (isNegativeDecimal(record.calculated.cashShouldDeposit)) {
    anomalies.push({
      field: 'cashShouldDeposit',
      label: `现金应存为负（${formatCurrency(record.calculated.cashShouldDeposit)}）`,
      value: record.calculated.cashShouldDeposit,
    });
  }
  return anomalies;
}

export type DailyInputFieldKey = keyof DailyRawInputDto;

export interface DailyInputFieldMeta {
  name: DailyInputFieldKey;
  label: string;
  kind: 'money' | 'decimal' | 'integer';
  allowNegative?: boolean;
  optional?: boolean;
  unit?: string;
  hint?: string;
}

export interface DailyInputGroupMeta {
  key: string;
  title: string;
  description: string;
  fields: DailyInputFieldMeta[];
}

export const DAILY_INPUT_GROUPS: readonly DailyInputGroupMeta[] = [
  {
    key: 'net-fee',
    title: '一、网费收入（线下 / 线上团购）',
    description: '线下现金网费支持录入负数（如退费/冲销场景）',
    fields: [
      { name: 'netFeeThirdParty', label: '第三方网费', kind: 'money', unit: '元' },
      {
        name: 'netFeeCash',
        label: '现金网费',
        kind: 'money',
        allowNegative: true,
        unit: '元',
        hint: '允许输入负数（按实际现金收支原样录入）',
      },
      { name: 'meituanAmount', label: '美团团购', kind: 'money', unit: '元' },
      { name: 'douyinAmount', label: '抖音团购', kind: 'money', unit: '元' },
    ],
  },
  {
    key: 'goods',
    title: '二、商品收入',
    description: '常规商品明细（含卡券抵扣，允许负数）与自选外设',
    fields: [
      { name: 'noodleSausageTissue', label: '泡面香肠纸巾', kind: 'money', unit: '元' },
      { name: 'snacks', label: '零食小吃', kind: 'money', unit: '元' },
      { name: 'fridgeDrinks', label: '冰箱饮料', kind: 'money', unit: '元' },
      { name: 'homemadeGoods', label: '自制商品', kind: 'money', unit: '元' },
      { name: 'friedRiceBowls', label: '炸食盖浇饭', kind: 'money', unit: '元' },
      { name: 'iceCream', label: '雪糕', kind: 'money', unit: '元' },
      { name: 'errandCigaretteBetelnut', label: '跑腿香烟代购', kind: 'money', unit: '元' },
      { name: 'waterBarTea', label: '水吧（含茶叶）', kind: 'money', unit: '元' },
      { name: 'goodsPrize', label: '商品兑奖', kind: 'money', unit: '元' },
      {
        name: 'goodsVoucherDeduction',
        label: '商品卡券抵扣',
        kind: 'money',
        allowNegative: true,
        unit: '元',
        hint: '允许负数，如 -170.30（按新模板直接扣除）',
      },
      { name: 'customPeripherals', label: '自选外设', kind: 'money', unit: '元' },
    ],
  },
  {
    key: 'reconcile',
    title: '三、对账与优惠',
    description: '抵用券、第三方核销总额及赠送奖励等对账字段',
    fields: [
      { name: 'voucherGiftAmount', label: '抵用券/赠送金额', kind: 'money', unit: '元' },
      { name: 'thirdPartyTotal', label: '第三方总额', kind: 'money', unit: '元' },
      { name: 'bossReward', label: '老板奖励', kind: 'money', unit: '元' },
      { name: 'rechargeGift', label: '充值赠送', kind: 'money', unit: '元' },
      { name: 'netFeeConsumption', label: '网费消费', kind: 'money', unit: '元' },
    ],
  },
  {
    key: 'usage',
    title: '四、上机与用电',
    description: '客流、时长、会员增长及可选当日用电数据',
    fields: [
      { name: 'onlineCount', label: '上机人次', kind: 'integer', unit: '人次' },
      { name: 'onlineDuration', label: '上机总时长', kind: 'decimal', unit: '小时' },
      { name: 'drinkCups', label: '饮品杯数', kind: 'integer', unit: '杯' },
      { name: 'newMembers', label: '新增会员', kind: 'integer', unit: '人' },
      {
        name: 'electricityUsage',
        label: '当日用电量',
        kind: 'decimal',
        optional: true,
        unit: '度',
        hint: '选填，留空则不计算单机时耗电',
      },
    ],
  },
];

export const EMPTY_DAILY_INPUT: DailyRawInputDto = {
  netFeeThirdParty: '0.00',
  netFeeCash: '0.00',
  meituanAmount: '0.00',
  douyinAmount: '0.00',
  noodleSausageTissue: '0.00',
  snacks: '0.00',
  fridgeDrinks: '0.00',
  homemadeGoods: '0.00',
  friedRiceBowls: '0.00',
  iceCream: '0.00',
  errandCigaretteBetelnut: '0.00',
  waterBarTea: '0.00',
  goodsPrize: '0.00',
  goodsVoucherDeduction: '0.00',
  customPeripherals: '0.00',
  voucherGiftAmount: '0.00',
  thirdPartyTotal: '0.00',
  bossReward: '0.00',
  rechargeGift: '0.00',
  netFeeConsumption: '0.00',
  onlineCount: 0,
  onlineDuration: '0.00',
  drinkCups: 0,
  newMembers: 0,
  electricityUsage: null,
};

export function validateDecimalString(
  rawValue: unknown,
  options: { allowNegative?: boolean; optional?: boolean; label?: string } = {},
): Promise<void> {
  const { allowNegative = false, optional = false, label = '数值' } = options;
  if (rawValue === null || rawValue === undefined || String(rawValue).trim() === '') {
    if (optional) {
      return Promise.resolve();
    }
    return Promise.reject(new Error(`请输入${label}`));
  }

  const trimmed = String(rawValue).trim();
  const pattern = allowNegative ? /^-?\d+(?:\.\d{1,4})?$/ : /^\d+(?:\.\d{1,4})?$/;
  if (!pattern.test(trimmed)) {
    return Promise.reject(
      new Error(
        allowNegative
          ? `${label}需为合法数字（支持负数，最多 4 位小数）`
          : `${label}需为非负数字（最多 4 位小数）`,
      ),
    );
  }
  return Promise.resolve();
}

export function normalizeDailyInputPayload(
  raw: Record<DailyInputFieldKey, string | number | null | undefined>,
): DailyRawInputDto {
  const str = (key: DailyInputFieldKey) => {
    const val = raw[key];
    return val === null || val === undefined || String(val).trim() === ''
      ? '0.00'
      : String(val).trim();
  };
  const optStr = (key: DailyInputFieldKey) => {
    const val = raw[key];
    if (val === null || val === undefined) {
      return null;
    }
    const trimmed = String(val).trim();
    return trimmed === '' ? null : trimmed;
  };
  const intVal = (key: DailyInputFieldKey) => {
    const val = raw[key];
    const num = Number(val ?? 0);
    return Number.isFinite(num) ? Math.trunc(num) : 0;
  };

  return {
    netFeeThirdParty: str('netFeeThirdParty'),
    netFeeCash: str('netFeeCash'),
    meituanAmount: str('meituanAmount'),
    douyinAmount: str('douyinAmount'),
    noodleSausageTissue: str('noodleSausageTissue'),
    snacks: str('snacks'),
    fridgeDrinks: str('fridgeDrinks'),
    homemadeGoods: str('homemadeGoods'),
    friedRiceBowls: str('friedRiceBowls'),
    iceCream: str('iceCream'),
    errandCigaretteBetelnut: str('errandCigaretteBetelnut'),
    waterBarTea: str('waterBarTea'),
    goodsPrize: str('goodsPrize'),
    goodsVoucherDeduction: str('goodsVoucherDeduction'),
    customPeripherals: str('customPeripherals'),
    voucherGiftAmount: str('voucherGiftAmount'),
    thirdPartyTotal: str('thirdPartyTotal'),
    bossReward: str('bossReward'),
    rechargeGift: str('rechargeGift'),
    netFeeConsumption: str('netFeeConsumption'),
    onlineCount: intVal('onlineCount'),
    onlineDuration: str('onlineDuration'),
    drinkCups: intVal('drinkCups'),
    newMembers: intVal('newMembers'),
    electricityUsage: optStr('electricityUsage'),
  };
}
