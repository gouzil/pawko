package pawko;

import org.json.JSONObject;

/** Android adapter; the Engine must hold its lock through the action. */
final class AlbumGuardImpl implements AlbumGuard {
    static String status(String value){
        switch(value){
            case "待确认导出": return "review"; case "执行中": return "running";
            case "已暂停": return "paused"; case "等待接手": return "waiting_transfer";
            case "待授权": return "authorization_required"; case "已取消": return "cancelled";
            case "失败": return "failed"; case "结果待核实": return "verifying";
            case "已完成": return "done"; default: return "failed";
        }
    }
    public String check(String user, String device, String currentView, String expectedView, Row job,
                        String action, long term, long revision, int cover, boolean allowed) {
        try {
            if (!allowed || user == null || user.isEmpty() || device == null || device.isEmpty() ||
                currentView == null || currentView.isEmpty() || !currentView.equals(expectedView) || job == null ||
                !"相册".equals(job.s("kind")) || !device.equals(job.s("exec"))) return "deny";
            String state=status(job.s("state"));
            JSONObject snapshot = new JSONObject().put("task_id", job.s("id")).put("owner_id", user)
                .put("executing_device", job.s("exec")).put("term", job.n("term")).put("view_id", currentView).put("revision", job.n("v"))
                .put("status", state).put("cover", job.n("cover")).put("count", job.n("count"))
                .put("confirmed", job.is("reviewConfirmed", "yes"))
                .put("receipt", job.s("sha").isEmpty() ? JSONObject.NULL : new JSONObject().put("digest", job.s("sha")));
            JSONObject request = new JSONObject().put("user", user).put("device", device)
                .put("view", currentView).put("expected_view", expectedView).put("task", job.s("id"))
                .put("action", action).put("term", term).put("job_term", job.n("term"))
                .put("revision", revision).put("job_revision", job.n("v"))
                .put("cover", cover).put("allowed", allowed).put("resource", job.s("guardResource")).put("snapshot", snapshot);
            if ("export.write".equals(action)) request.put("exporter",job.s("guardExporter"))
                .put("exporter_version",job.n("guardInterfaceVersion")).put("exporter_package_version",job.s("guardPackageVersion"));
            long result = NshAlbumBridge.call(5, request.toString());
            return result == 1 ? "apply" : result == 2 ? "duplicate" : "deny";
        } catch (Exception | LinkageError failure) {
            return "deny";
        }
    }
}
