import { formatCurrency, formatPlainDecimal, isNegativeDecimal } from '../utils/business';

export interface MoneyTextProps {
  value: string | number | null | undefined;
  /** 是否显示 ¥ 符号（默认 true） */
  currency?: boolean;
  decimals?: number;
  strong?: boolean;
}

export function MoneyText({
  value,
  currency = true,
  decimals = 2,
  strong = false,
}: MoneyTextProps) {
  const negative = isNegativeDecimal(value);
  const text = currency ? formatCurrency(value, decimals) : formatPlainDecimal(value, decimals);

  return (
    <span
      className={`nbs-tabular${negative ? ' nbs-negative' : ''}`}
      style={strong && !negative ? { fontWeight: 600 } : undefined}
    >
      {text}
    </span>
  );
}
