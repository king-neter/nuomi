import { LeftOutlined, RightOutlined } from '@ant-design/icons';
import { Button, Input, Space } from 'antd';
import { isValidMonth, shiftMonth } from '../utils/business';

export interface MonthSelectorProps {
  value: string;
  onChange: (month: string) => void;
  disabled?: boolean;
  size?: 'small' | 'middle' | 'large';
}

export function MonthSelector({ value, onChange, disabled = false, size }: MonthSelectorProps) {
  return (
    <Space.Compact size={size}>
      <Button
        icon={<LeftOutlined />}
        aria-label="上一个月"
        disabled={disabled}
        onClick={() => onChange(shiftMonth(value, -1))}
      />
      <Input
        type="month"
        aria-label="选择月份"
        value={value}
        disabled={disabled}
        style={{ width: 150 }}
        onChange={(e) => {
          const next = e.target.value;
          if (isValidMonth(next)) {
            onChange(next);
          }
        }}
      />
      <Button
        icon={<RightOutlined />}
        aria-label="下一个月"
        disabled={disabled}
        onClick={() => onChange(shiftMonth(value, 1))}
      />
    </Space.Compact>
  );
}
