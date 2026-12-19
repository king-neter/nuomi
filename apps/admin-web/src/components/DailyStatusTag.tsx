import { Tag } from 'antd';
import { getDailyStatusMeta } from '../utils/business';

export interface DailyStatusTagProps {
  status: string;
}

export function DailyStatusTag({ status }: DailyStatusTagProps) {
  const meta = getDailyStatusMeta(status);
  return (
    <Tag color={meta.color} style={{ marginInlineEnd: 0 }}>
      {meta.label}
    </Tag>
  );
}
