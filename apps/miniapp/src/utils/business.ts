import { ApiError } from '@/api/client';
import type { DailyRawInputDto } from '@/api/business';

function getCurrentYearMonth(): string {
  const now = new Date();
  return `${now.getFullYear()}-${String(now.getMonth() + 1).padStart(2, '0')}`;
}

export const DEFAULT_BUSINESS_MONTH = getCurrentYearMonth();

export interface StatusMeta {
  label: string;
  color: string;
  bg: string;
  border: string;
}

const STATUS_META_MAP: Record<string, StatusMeta> = {
  DRAFT: {
    label: '草稿',
    color: '#475569',
    bg: '#f1f5f9',
    border: '#cbd5e1',
  },
  PENDING_REVIEW: {
    label: '待审核',
    color: '#b45309',
    bg: '#fffbeb',
    border: '#fde68a',
  },
  REJECTED: {
    label: '已驳回',
    color: '#b91c1c',
    bg: '#fef2f2',
    border: '#fecaca',
  },
  APPROVED: {
    label: '已审核',
    color: '#15803d',
    bg: '#f0fdf4',
    border: '#bbf7d0',
  },
  LOCKED: {
    label: '已锁定',
    color: '#1d4ed8',
    bg: '#eff6ff',
    border: '#bfdbfe',
  },
};

export function getStatusMeta(status: string | null | undefined): StatusMeta {
  const key = (status ?? '').trim().toUpperCase();
  return STATUS_META_MAP[key] ?? {
    label: status || '未知状态',
    color: '#475569',
    bg: '#f1f5f9',
    border: '#cbd5e1',
  };
}

const SOURCE_TYPE_LABEL_MAP: Record<string, string> = {
  MINI_PROGRAM: '小程序录入',
  ADMIN_WEB: '管理后台',
  SYSTEM_CALCULATION: '系统计算',
};

export function getSourceTypeLabel(sourceType: string | null | undefined): string {
  const key = (sourceType ?? '').trim().toUpperCase();
  return SOURCE_TYPE_LABEL_MAP[key] ?? (sourceType || '未知来源');
}

const REVIEW_ACTION_LABEL_MAP: Record<string, string> = {
  CREATE: '创建草稿',
  UPDATE: '更新数据',
  SUBMIT: '提交审核',
  WITHDRAW: '撤回申请',
  APPROVE: '审核通过',
  REJECT: '审核驳回',
  LOCK: '锁定归档',
  CORRECT: '数据修正',
};

export function getReviewActionLabel(action: string | null | undefined): string {
  const key = (action ?? '').trim().toUpperCase();
  return REVIEW_ACTION_LABEL_MAP[key] ?? (action || '操作记录');
}

/**
 * 判断后端十进制字符串是否为负数（仅用于红字高亮展示，不用于正式财务计算）。
 */
export function isNegativeDecimal(value: string | number | null | undefined): boolean {
  if (value === null || value === undefined) {
    return false;
  }
  const str = String(value).trim();
  if (!str) {
    return false;
  }
  if (!str.startsWith('-')) {
    return false;
  }
  const num = Number(str);
  return Number.isFinite(num) && num < 0;
}

/**
 * 格式化金额字符串（千分位展示 + 固定 2 位小数），保留负号。
 * 直接对后端返回的十进制字符串进行文本级格式化，避免浮点误差。
 */
export function formatMoney(
  value: string | number | null | undefined,
  options: { withSymbol?: boolean; emptyText?: string } = {},
): string {
  const { withSymbol = true, emptyText = '--' } = options;
  if (value === null || value === undefined) {
    return emptyText;
  }
  const raw = String(value).trim();
  if (!raw) {
    return emptyText;
  }
  const match = raw.match(/^([+-]?)(\d+)(?:\.(\d+))?$/);
  if (!match) {
    return raw;
  }
  const sign = match[1] === '-' && Number(raw) !== 0 ? '-' : '';
  const intPart = match[2].replace(/^0+(?=\d)/, '');
  const decRaw = match[3] ?? '';
  const decPart = decRaw.padEnd(2, '0').slice(0, 2);
  const grouped = intPart.replace(/\B(?=(\d{3})+(?!\d))/g, ',');
  const symbol = withSymbol ? '¥' : '';
  return `${sign}${symbol}${grouped}.${decPart}`;
}

/**
 * 将后端小数比率字符串（如 "0.6306"）格式化为百分比（"63.06%"）。
 * 使用纯字符串移位避免浮点精度问题。
 */
export function formatPercent(value: string | null | undefined, digits = 2): string {
  if (value === null || value === undefined) {
    return '--';
  }
  const raw = String(value).trim();
  if (!raw) {
    return '--';
  }
  if (raw.endsWith('%')) {
    return raw;
  }
  const match = raw.match(/^([+-]?)(\d+)(?:\.(\d+))?$/);
  if (!match) {
    return raw;
  }
  const sign = match[1] === '-' && Number(raw) !== 0 ? '-' : '';
  const intPart = match[2];
  const decPart = (match[3] ?? '').padEnd(2 + digits, '0');
  const shiftedInt = (intPart + decPart.slice(0, 2)).replace(/^0+(?=\d)/, '');
  const shiftedDec = digits > 0 ? decPart.slice(2, 2 + digits) : '';
  return digits > 0 ? `${sign}${shiftedInt}.${shiftedDec}%` : `${sign}${shiftedInt}%`;
}

/**
 * 计算两个非负十进制字符串的展示占比（仅用于进度条宽度百分比 0~100）。
 */
export function calcDisplayRatioPercent(
  part: string | null | undefined,
  total: string | null | undefined,
): number {
  const p = Number(part ?? 0);
  const t = Number(total ?? 0);
  if (!Number.isFinite(p) || !Number.isFinite(t) || t <= 0 || p <= 0) {
    return 0;
  }
  return Math.min(100, Math.max(0, Math.round((p / t) * 100)));
}

export function getTodayDate(): string {
  const now = new Date();
  const pad = (n: number) => String(n).padStart(2, '0');
  return `${now.getFullYear()}-${pad(now.getMonth() + 1)}-${pad(now.getDate())}`;
}

export function shiftMonth(month: string, delta: number): string {
  const match = month.match(/^(\d{4})-(\d{2})$/);
  if (!match) {
    return DEFAULT_BUSINESS_MONTH;
  }
  const year = Number(match[1]);
  const mon = Number(match[2]);
  const total = year * 12 + (mon - 1) + delta;
  const nextYear = Math.floor(total / 12);
  const nextMon = ((total % 12) + 12) % 12 + 1;
  return `${String(nextYear).padStart(4, '0')}-${String(nextMon).padStart(2, '0')}`;
}

export function formatMonthLabel(month: string): string {
  const match = month.match(/^(\d{4})-(\d{2})$/);
  if (!match) {
    return month;
  }
  return `${match[1]}年${Number(match[2])}月`;
}

export function formatApiError(err: unknown, fallback: string): string {
  if (err instanceof ApiError) {
    return err.message || `${fallback}（${err.code}）`;
  }
  return err instanceof Error ? err.message : fallback;
}

export interface RawInputFormState {
  netFeeThirdParty: string;
  netFeeCash: string;
  meituanAmount: string;
  douyinAmount: string;
  noodleSausageTissue: string;
  snacks: string;
  fridgeDrinks: string;
  homemadeGoods: string;
  friedRiceBowls: string;
  iceCream: string;
  errandCigaretteBetelnut: string;
  waterBarTea: string;
  goodsPrize: string;
  goodsVoucherDeduction: string;
  customPeripherals: string;
  voucherGiftAmount: string;
  thirdPartyTotal: string;
  bossReward: string;
  rechargeGift: string;
  netFeeConsumption: string;
  onlineCount: string;
  onlineDuration: string;
  drinkCups: string;
  newMembers: string;
  electricityUsage: string;
}

export function createEmptyRawInputForm(): RawInputFormState {
  return {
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
    onlineCount: '0',
    onlineDuration: '0.00',
    drinkCups: '0',
    newMembers: '0',
    electricityUsage: '',
  };
}

export function rawInputDtoToForm(input: DailyRawInputDto): RawInputFormState {
  return {
    netFeeThirdParty: input.netFeeThirdParty ?? '0.00',
    netFeeCash: input.netFeeCash ?? '0.00',
    meituanAmount: input.meituanAmount ?? '0.00',
    douyinAmount: input.douyinAmount ?? '0.00',
    noodleSausageTissue: input.noodleSausageTissue ?? '0.00',
    snacks: input.snacks ?? '0.00',
    fridgeDrinks: input.fridgeDrinks ?? '0.00',
    homemadeGoods: input.homemadeGoods ?? '0.00',
    friedRiceBowls: input.friedRiceBowls ?? '0.00',
    iceCream: input.iceCream ?? '0.00',
    errandCigaretteBetelnut: input.errandCigaretteBetelnut ?? '0.00',
    waterBarTea: input.waterBarTea ?? '0.00',
    goodsPrize: input.goodsPrize ?? '0.00',
    goodsVoucherDeduction: input.goodsVoucherDeduction ?? '0.00',
    customPeripherals: input.customPeripherals ?? '0.00',
    voucherGiftAmount: input.voucherGiftAmount ?? '0.00',
    thirdPartyTotal: input.thirdPartyTotal ?? '0.00',
    bossReward: input.bossReward ?? '0.00',
    rechargeGift: input.rechargeGift ?? '0.00',
    netFeeConsumption: input.netFeeConsumption ?? '0.00',
    onlineCount: String(input.onlineCount ?? 0),
    onlineDuration: input.onlineDuration ?? '0.00',
    drinkCups: String(input.drinkCups ?? 0),
    newMembers: String(input.newMembers ?? 0),
    electricityUsage: input.electricityUsage ?? '',
  };
}

export interface DecimalFieldValidationResult {
  ok: true;
  value: string;
}

export interface FieldValidationError {
  ok: false;
  error: string;
}

export function normalizeDecimalField(
  raw: string,
  label: string,
  options: { allowNegative?: boolean; allowEmpty?: boolean } = {},
): DecimalFieldValidationResult | FieldValidationError {
  const trimmed = raw.trim();
  if (!trimmed) {
    if (options.allowEmpty) {
      return { ok: true, value: '' };
    }
    return { ok: true, value: '0.00' };
  }
  const pattern = options.allowNegative ? /^-?\d+(\.\d{1,2})?$/ : /^\d+(\.\d{1,2})?$/;
  if (!pattern.test(trimmed)) {
    return {
      ok: false,
      error: options.allowNegative
        ? `「${label}」格式不正确，请输入合法金额（支持正数/负数/零，最多2位小数）`
        : `「${label}」格式不正确，请输入非负金额（最多2位小数）`,
    };
  }
  const normalized = trimmed.includes('.') ? trimmed : `${trimmed}.00`;
  return { ok: true, value: normalized };
}

export function normalizeNonNegativeInt(
  raw: string,
  label: string,
): { ok: true; value: number } | FieldValidationError {
  const trimmed = raw.trim();
  if (!trimmed) {
    return { ok: true, value: 0 };
  }
  if (!/^\d+$/.test(trimmed)) {
    return { ok: false, error: `「${label}」请输入非负整数` };
  }
  const num = Number(trimmed);
  if (!Number.isSafeInteger(num) || num < 0) {
    return { ok: false, error: `「${label}」数值超出有效范围` };
  }
  return { ok: true, value: num };
}

export interface FieldGroupItem {
  key: keyof RawInputFormState;
  label: string;
  unit?: string;
  kind: 'money' | 'int' | 'duration' | 'electricity';
  allowNegative?: boolean;
  hint?: string;
  placeholder?: string;
}

export interface FieldGroupConfig {
  id: string;
  title: string;
  subtitle: string;
  accent: string;
  fields: FieldGroupItem[];
}

export const RAW_INPUT_GROUPS: readonly FieldGroupConfig[] = [
  {
    id: 'netFee',
    title: '网费收入（线下 / 线上）',
    subtitle: '含三方通道、现金及美团/抖音团购',
    accent: '#1677ff',
    fields: [
      { key: 'netFeeThirdParty', label: '网费收入三方', unit: '元', kind: 'money', placeholder: '0.00' },
      {
        key: 'netFeeCash',
        label: '网费收入现金',
        unit: '元',
        kind: 'money',
        allowNegative: true,
        hint: '允许正数/负数/零，按用户输入保存',
        placeholder: '可输入负数如 -59.00',
      },
      { key: 'meituanAmount', label: '美团', unit: '元', kind: 'money', placeholder: '0.00' },
      { key: 'douyinAmount', label: '抖音', unit: '元', kind: 'money', placeholder: '0.00' },
    ],
  },
  {
    id: 'goods',
    title: '商品收入',
    subtitle: '零售、自制商品、代购与餐饮水吧',
    accent: '#0891b2',
    fields: [
      { key: 'noodleSausageTissue', label: '泡面香肠纸巾', unit: '元', kind: 'money', placeholder: '0.00' },
      { key: 'snacks', label: '零食小吃', unit: '元', kind: 'money', placeholder: '0.00' },
      { key: 'fridgeDrinks', label: '冰箱饮料', unit: '元', kind: 'money', placeholder: '0.00' },
      { key: 'homemadeGoods', label: '自制商品', unit: '元', kind: 'money', placeholder: '0.00' },
      { key: 'friedRiceBowls', label: '炸食盖浇饭', unit: '元', kind: 'money', placeholder: '0.00' },
      { key: 'iceCream', label: '雪糕', unit: '元', kind: 'money', placeholder: '0.00' },
      { key: 'errandCigaretteBetelnut', label: '跑腿香烟代购', unit: '元', kind: 'money', placeholder: '0.00' },
      { key: 'waterBarTea', label: '水吧（含茶叶）', unit: '元', kind: 'money', placeholder: '0.00' },
      { key: 'goodsPrize', label: '商品兑奖', unit: '元', kind: 'money', placeholder: '0.00' },
      {
        key: 'goodsVoucherDeduction',
        label: '商品卡券抵扣',
        unit: '元',
        kind: 'money',
        allowNegative: true,
        hint: '允许负数，如 -170.30',
        placeholder: '可输入负数如 -170.30',
      },
      { key: 'customPeripherals', label: '自选外设', unit: '元', kind: 'money', placeholder: '0.00' },
    ],
  },
  {
    id: 'reconcile',
    title: '对账与优惠',
    subtitle: '单独统计与现金应存对账依据',
    accent: '#7c3aed',
    fields: [
      { key: 'voucherGiftAmount', label: '卡券赠送金额', unit: '元', kind: 'money', placeholder: '0.00' },
      { key: 'thirdPartyTotal', label: '三方合计', unit: '元', kind: 'money', placeholder: '0.00' },
      { key: 'bossReward', label: 'BOSS 奖励', unit: '元', kind: 'money', placeholder: '0.00' },
      { key: 'rechargeGift', label: '充值赠送', unit: '元', kind: 'money', placeholder: '0.00' },
    ],
  },
  {
    id: 'usage',
    title: '上机与经营数据',
    subtitle: '计费系统消耗、上机时长与会员数',
    accent: '#16a34a',
    fields: [
      { key: 'netFeeConsumption', label: '网费消耗', unit: '元', kind: 'money', placeholder: '0.00' },
      { key: 'onlineCount', label: '上机人次', unit: '人', kind: 'int', placeholder: '0' },
      { key: 'onlineDuration', label: '上机时长', unit: '小时', kind: 'duration', placeholder: '0.00' },
      { key: 'drinkCups', label: '饮品杯数', unit: '杯', kind: 'int', placeholder: '0' },
      { key: 'newMembers', label: '新会员', unit: '人', kind: 'int', placeholder: '0' },
      {
        key: 'electricityUsage',
        label: '用电量（选填）',
        unit: '度',
        kind: 'electricity',
        hint: '暂未抄表可留空',
        placeholder: '选填',
      },
    ],
  },
];

export function buildRawInputPayload(
  form: RawInputFormState,
): { ok: true; input: DailyRawInputDto } | FieldValidationError {
  const result: Record<string, string | number | null> = {};

  for (const group of RAW_INPUT_GROUPS) {
    for (const field of group.fields) {
      const raw = form[field.key];
      if (field.kind === 'int') {
        const check = normalizeNonNegativeInt(raw, field.label);
        if (!check.ok) {
          return check;
        }
        result[field.key] = check.value;
      } else if (field.kind === 'electricity') {
        const check = normalizeDecimalField(raw, field.label, { allowEmpty: true });
        if (!check.ok) {
          return check;
        }
        result[field.key] = check.value ? check.value : null;
      } else {
        const check = normalizeDecimalField(raw, field.label, {
          allowNegative: Boolean(field.allowNegative),
        });
        if (!check.ok) {
          return check;
        }
        result[field.key] = check.value;
      }
    }
  }

  return { ok: true, input: result as unknown as DailyRawInputDto };
}
