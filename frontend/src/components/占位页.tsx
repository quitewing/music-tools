interface 占位页属性 {
  标题: string;
  说明: string;
}

/** 各业务页在后续任务中实现，这里仅提供统一占位骨架 */
export default function 占位页({ 标题, 说明 }: 占位页属性) {
  return (
    <div className="page">
      <div className="page-head">
        <div>
          <h1>{标题}</h1>
          <div className="sub">{说明}</div>
        </div>
      </div>
      <div className="empty">
        此页面为占位骨架，将在后续开发任务中实现
        <div className="muted" style={{ marginTop: 8, fontSize: 12 }}>
          参考原型：prototype/ 目录 · 任务清单：docs/开发计划.md
        </div>
      </div>
    </div>
  );
}
