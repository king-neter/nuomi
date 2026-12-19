import { Button, Result } from 'antd';
import { useNavigate } from 'react-router-dom';

interface UnknownComponentPageProps {
  componentKey?: string | null;
}

export function UnknownComponentPage({ componentKey }: UnknownComponentPageProps) {
  const navigate = useNavigate();

  return (
    <Result
      status="warning"
      title="组件未在本地白名单注册"
      subTitle={`安全策略已拒绝渲染未知组件标识：${componentKey || '（空）'}。请联系管理员检查菜单配置。`}
      extra={
        <Button type="primary" onClick={() => navigate('/')}>
          返回首页
        </Button>
      }
    />
  );
}
