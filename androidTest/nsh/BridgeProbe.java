package pawko;

import org.json.JSONObject;

public final class BridgeProbe {
    private static long call(int op, JSONObject value) { return NshAlbumBridge.call(op, value.toString()); }
    private static void check(boolean value) { if (!value) throw new AssertionError("Rust bridge test failed"); }
    public static void run() throws Exception {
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
        job.set("state", "执行中");
        check("deny".equals(guard.check("test-user", "test-phone", "view-a", "view-a", job, "export.write", 7, 4, 0, true)));
        job.set("guardExporter","画册","guardPackageVersion","1.0.0","guardInterfaceVersion",1);
        check("apply".equals(guard.check("test-user", "test-phone", "view-a", "view-a", job, "export.write", 7, 4, 0, true)));
        check("deny".equals(guard.check("test-user", "test-phone", "view-a", "view-a", job, "export.write", 7, 4, 0, false)));
        job.set("guardExporter","紧凑");check("apply".equals(guard.check("test-user", "test-phone", "view-a", "view-a", job, "export.write", 7, 4, 0, true)));
        job.set("guardExporter","伪造");check("deny".equals(guard.check("test-user", "test-phone", "view-a", "view-a", job, "export.write", 7, 4, 0, true)));
        job.set("guardExporter","画册","guardInterfaceVersion",2);check("deny".equals(guard.check("test-user", "test-phone", "view-a", "view-a", job, "export.write", 7, 4, 0, true)));
        job.set("guardInterfaceVersion",1,"guardPackageVersion","2.0.0");check("deny".equals(guard.check("test-user", "test-phone", "view-a", "view-a", job, "export.write", 7, 4, 0, true)));
        job.set("state", "已暂停");
        check("apply".equals(guard.check("test-user", "test-phone", "view-a", "view-a", job, "cover.select", 7, 4, 2, true)));
        job.set("state", "已完成", "reviewConfirmed", "yes", "sha", "test-digest", "guardResource", "dir-test-directory-hash");
        check("deny".equals(guard.check("test-user", "test-phone", "view-a", "view-a", job, "export.copy", 7, 4, 0, true)));
        job.set("guardResource", "private-album");
        check("deny".equals(guard.check("test-user", "test-phone", "view-a", "view-a", job, "export.copy", 7, 4, 0, true)));
        job.set("guardResource", "dir-test-directory-hash");
        check("deny".equals(guard.check("test-user", "test-phone", "view-a", "view-a", job, "export.copy", 7, 4, 0, false)));
        job.set("state", "结果待核实", "reviewConfirmed", "yes", "sha", "");
        check("duplicate".equals(guard.check("test-user", "test-phone", "view-a", "view-a", job, "export.confirm", 7, 4, 0, true)));
        check("deny".equals(guard.check("test-user", "test-phone", "view-a", "view-a", job, "export.confirm", 7, 3, 0, true)));
    }
}
