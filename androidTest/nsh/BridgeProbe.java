package pawko;

import org.json.JSONObject;

public final class BridgeProbe {
    private static long call(int op, JSONObject value) { return NshAlbumBridge.call(op, value.toString()); }
    private static void check(boolean value) { if (!value) throw new AssertionError("Rust bridge test failed"); }
    public static void run() throws Exception {
        JSONObject identity = new JSONObject().put("user", "test-user").put("device", "test-phone");
        long generation = call(0, identity);
        check(generation > 0);
        JSONObject request = new JSONObject().put("generation", generation).put("action", "cover.select")
            .put("task", "test-task").put("resource", "test-resource");
        JSONObject snapshot = new JSONObject().put("task_id", "test-task").put("owner_id", "test-user")
            .put("executing_device", "test-phone").put("revision", 4).put("status", "review")
            .put("cover", 1).put("count", 3).put("confirmed", false).put("receipt", JSONObject.NULL);
        JSONObject intent = new JSONObject().put("type", "select_cover").put("task_id", "test-task")
            .put("expected_revision", 4).put("cover", 2);
        request.put("snapshot", snapshot).put("intent", intent);
        check(call(4, request) == 0);
        check(call(2, request) == -1);
        request.put("consent", true).put("system", true);
        check(call(2, request) == 1);
        check(call(4, request) == 1);
        intent.put("expected_revision", 3);
        check(call(4, request) == 0);
        intent.put("expected_revision", 4);
        check(call(3, request) == 1);
        check(call(4, request) == 0);
        check(call(2, request) == 1);
        long other = call(0, new JSONObject().put("user", "other-user").put("device", "test-phone"));
        check(other > generation && call(4, request) == -1);
        request.put("generation", other);
        check(call(4, request) == 0);
        check(call(2, request) == 1);
        check(call(4, request) == 0); // Old user's snapshot cannot cross into the new session.
        check(call(1, request) == 1 && call(4, request) == -1);
        AlbumGuard guard = new AlbumGuardImpl();
        Row job = new Row("id", "test-task", "kind", "相册", "exec", "test-phone", "term", 7,
            "v", 4, "state", "待确认导出", "cover", 1, "count", 3);
        check("apply".equals(guard.check("test-user", "test-phone", "view-a", "view-a", job, "cover.select", 7, 4, 2, true)));
        check("deny".equals(guard.check("test-user", "test-phone", "view-a", "view-a", job, "cover.select", 7, 4, 2, false)));
        check("deny".equals(guard.check("test-user", "test-phone", "view-a", "old-view", job, "cover.select", 7, 4, 2, true)));
        check("deny".equals(guard.check("test-user", "other-phone", "view-a", "view-a", job, "cover.select", 7, 4, 2, true)));
        check("deny".equals(guard.check("test-user", "test-phone", "view-a", "view-a", job, "cover.select", 6, 4, 2, true)));
        check("deny".equals(guard.check("test-user", "test-phone", "view-a", "view-a", job, "cover.select", 7, 3, 2, true)));
        check("deny".equals(guard.check("test-user", "test-phone", "view-a", "view-a", job, "cover.select", 7, 4, 4, true)));
        check("apply".equals(guard.check("test-user", "test-phone", "view-a", "view-a", job, "export.confirm", 7, 4, 0, true)));
        check("deny".equals(guard.check("test-user", "test-phone", "view-a", "view-a", job, "export.write", 7, 4, 0, true)));
        job.set("state", "已完成", "reviewConfirmed", "yes", "sha", "test-digest", "guardResource", "test-directory-hash");
        check("deny".equals(guard.check("test-user", "test-phone", "view-a", "view-a", job, "export.copy", 7, 4, 0, true)));
        job.set("state", "结果待核实", "reviewConfirmed", "yes", "sha", "");
        check("duplicate".equals(guard.check("test-user", "test-phone", "view-a", "view-a", job, "export.confirm", 7, 4, 0, true)));
        check("deny".equals(guard.check("test-user", "test-phone", "view-a", "view-a", job, "export.confirm", 7, 3, 0, true)));
    }
}
