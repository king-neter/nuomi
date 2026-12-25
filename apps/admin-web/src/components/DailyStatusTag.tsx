import { Tag } from 'antd';
import { useDictData } from '../hooks/useDictData';
import { getDailyStatusMeta } from '../utils/business';

export interface DailyStatusTagProps {
  status: string;
}

export function DailyStatusTag({ status }: DailyStatusTagProps) {
  const { getDictItem } = useDictData('daily_status');
  const dictItem = getDictItem(status);
  const fallback = getDailyStatusMeta(status);
  const label = dictItem?.itemLabel ?? fallback.label;
  const color = dictItem?.tagColor || fallback.color;

  return (
    <Tag color={color} style={{ marginInlineEnd: 0 }}>
      {label}
    </Tag>
  );
}
