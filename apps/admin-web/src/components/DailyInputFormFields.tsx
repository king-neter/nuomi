import { Card, Col, Form, Input, InputNumber, Row, Space, Tag, Typography } from 'antd';
import {
  DAILY_INPUT_GROUPS,
  type DailyInputFieldMeta,
  validateDecimalString,
} from '../utils/business';

export interface DailyInputFormFieldsProps {
  /** antd Form.Item 嵌套路径前缀，默认 ['input'] */
  namePrefix?: (string | number)[];
  disabled?: boolean;
}

function renderFieldControl(field: DailyInputFieldMeta, disabled: boolean) {
  if (field.kind === 'integer') {
    return (
      <InputNumber
        min={0}
        precision={0}
        disabled={disabled}
        style={{ width: '100%' }}
        placeholder="0"
        suffix={field.unit}
      />
    );
  }
  return (
    <Input
      disabled={disabled}
      placeholder={field.optional ? '选填' : '0.00'}
      suffix={
        field.unit ? (
          <Typography.Text type="secondary" style={{ fontSize: 12 }}>
            {field.unit}
          </Typography.Text>
        ) : undefined
      }
      style={{ fontVariantNumeric: 'tabular-nums' }}
    />
  );
}

export function DailyInputFormFields({
  namePrefix = ['input'],
  disabled = false,
}: DailyInputFormFieldsProps) {
  return (
    <Space orientation="vertical" size="middle" style={{ width: '100%' }}>
      {DAILY_INPUT_GROUPS.map((group) => (
        <Card
          key={group.key}
          size="small"
          title={
            <Space size={8} wrap>
              <span>{group.title}</span>
              <Typography.Text type="secondary" style={{ fontSize: 12, fontWeight: 400 }}>
                {group.description}
              </Typography.Text>
            </Space>
          }
        >
          <Row gutter={[12, 4]}>
            {group.fields.map((field) => (
              <Col xs={24} sm={12} key={field.name}>
                <Form.Item
                  name={[...namePrefix, field.name]}
                  label={
                    <Space size={4}>
                      <span>{field.label}</span>
                      {field.allowNegative && (
                        <Tag color="warning" style={{ marginInlineEnd: 0, fontSize: 11, lineHeight: '16px' }}>
                          可负
                        </Tag>
                      )}
                    </Space>
                  }
                  extra={field.hint}
                  rules={
                    field.kind === 'integer'
                      ? [
                          { required: true, message: `请输入${field.label}` },
                          { type: 'number', min: 0, message: `${field.label}不能为负数` },
                        ]
                      : [
                          {
                            validator: (_, val: unknown) =>
                              validateDecimalString(val, {
                                allowNegative: field.allowNegative,
                                optional: field.optional,
                                label: field.label,
                              }),
                          },
                        ]
                  }
                >
                  {renderFieldControl(field, disabled)}
                </Form.Item>
              </Col>
            ))}
          </Row>
        </Card>
      ))}
    </Space>
  );
}
