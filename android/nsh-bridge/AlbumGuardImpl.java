package pawko;

import org.json.JSONObject;

/** Android adapter; the Engine must hold its lock through the action. */
final class AlbumGuardImpl implements AlbumGuard {
    public String check(String user, String device, String currentView, String expectedView, Row job,
                        String action, long term, long revision, int cover, boolean allowed) {
        try {
            if (!allowed || user == null || user.isEmpty() || device == null || device.isEmpty() ||
                currentView == null || currentView.isEmpty() || !currentView.equals(expectedView) || job == null ||
                !"相册".equals(job.s("kind")) || !device.equals(job.s("exec"))) return "deny";
            String state;
            switch (job.s("state")) {
                case "待确认导出": state="review"; break;
                case "执行中": state="running"; break;
                case "结果待核实": state="verifying"; break;
                case "已完成": state="done"; break;
                default: return "deny";
            }
            JSONObject snapshot = new JSONObject().put("task_id", job.s("id")).put("owner_id", user)
                .put("executing_device", job.s("exec")).put("revision", job.n("v"))
                .put("status", state).put("cover", job.n("cover")).put("count", job.n("count"))
                .put("confirmed", job.is("reviewConfirmed", "yes"))
                .put("receipt", job.s("sha").isEmpty() ? JSONObject.NULL : new JSONObject().put("digest", job.s("sha")));
            JSONObject request = new JSONObject().put("user", user).put("device", device)
                .put("view", currentView).put("expected_view", expectedView).put("task", job.s("id"))
                .put("action", action).put("term", term).put("job_term", job.n("term"))
                .put("revision", revision).put("job_revision", job.n("v"))
                .put("cover", cover).put("allowed", allowed).put("snapshot", snapshot);
            long result = NshAlbumBridge.call(5, request.toString());
            return result == 1 ? "apply" : result == 2 ? "duplicate" : "deny";
        } catch (Exception | LinkageError failure) {
            return "deny";
        }
    }
}
