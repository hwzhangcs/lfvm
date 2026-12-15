import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useNavigate } from "@tanstack/react-router";
import { Alert, App, Button, Space } from "antd";
import { useState } from "react";
import { api, errorMessage, inDesktop, invalidateProject, queryKeys } from "../api";
import { t } from "../locales/zh-CN";
import { ImpactDialog } from "./ImpactDialog";

/** 存在未处置的未完成操作时的处置提示（SRS 6.1.1“用户处置”）。 */
export function IncompleteBanner({ projectId, incomplete }: { projectId: string; incomplete: boolean }) {
  const { modal, message } = App.useApp();
  const qc = useQueryClient();
  const navigate = useNavigate();
  const [retryOpId, setRetryOpId] = useState<string | null>(null);
  const op = useQuery({
    queryKey: queryKeys.incomplete(projectId),
    queryFn: () => api.openIncomplete(projectId),
    enabled: inDesktop && incomplete,
  });
  const o = op.data;
  const showBanner = incomplete && !!o;
  if (!showBanner && retryOpId === null) return null;

  const keep = () => {
    if (!o) return;
    modal.confirm({
      title: t.ops.keepConfirm,
      content: t.ops.keepConfirmDesc,
      okText: t.ops.keepCurrent,
      cancelText: t.common.cancel,
      onOk: async () => {
        try {
          await api.resolveIncomplete(projectId, o.operation_id);
          message.success(t.ops.resolved);
        } catch (e) {
          message.error(errorMessage(e));
        } finally {
          void invalidateProject(qc, projectId);
        }
      },
    });
  };

  return (
    <>
      {showBanner && (
        <div style={{ padding: "16px 28px 0" }}>
          <Alert
            type="warning"
            showIcon
            style={{ marginBottom: 16 }}
            title={t.ops.incompleteTitle}
            description={t.ops.incompleteDesc(o.target_label)}
            action={
              <Space direction="vertical">
                <Button
                  size="small"
                  block
                  onClick={() =>
                    navigate({
                      to: "/projects/$projectId/backups",
                      params: { projectId },
                      search: { op: o.operation_id },
                    })
                  }
                >
                  {t.ops.viewDetail}
                </Button>
                <Button size="small" block type="primary" onClick={() => setRetryOpId(o.operation_id)}>
                  {t.ops.retry}
                </Button>
                <Button size="small" block onClick={keep}>
                  {t.ops.keepCurrent}
                </Button>
              </Space>
            }
          />
        </div>
      )}
      {retryOpId !== null && (
        <ImpactDialog
          open
          projectId={projectId}
          title={t.restoreVersion.retryTitle}
          plan={(task, ch) => api.planRetry(projectId, retryOpId, task, ch)}
          run={(fp, rid, task, ch) => api.retryOperation(projectId, rid, retryOpId, fp, task, ch)}
          onClose={() => setRetryOpId(null)}
        />
      )}
    </>
  );
}
