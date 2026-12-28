package pawko;

/** Pure gate for one test page; no business operation is performed here. */
final class ReviewSafety {
    static String line(String device){return "执行设备："+device+" · 状态：待确认";}
    static boolean permits(String expectedTask,String actualTask,String device,String status,int statuses,int buttons,boolean enabled,boolean clickable,boolean buttonRole){
        return expectedTask!=null&&!expectedTask.isEmpty()&&expectedTask.equals(actualTask)&&device!=null&&!device.isEmpty()&&
            line(device).equals(status)&&statuses==1&&buttons==1&&enabled&&clickable&&buttonRole;
    }
    static void selfTest(){
        String status=line("test-device");
        if(!permits("one","one","test-device",status,1,1,true,true,true))throw new AssertionError("review positive");
        if(permits("one","two","test-device",status,1,1,true,true,true))throw new AssertionError("wrong task accepted");
        if(permits("one","one","test-device","执行设备：test-device · 状态：已完成",1,1,true,true,true))throw new AssertionError("completed accepted");
        if(permits("one","one","test-device","无关文本待确认",1,1,true,true,true))throw new AssertionError("unrelated accepted");
        if(permits("one","one","test-device",status,1,2,true,true,true))throw new AssertionError("ambiguous accepted");
        if(permits("one","one","test-device",status,1,1,false,true,true)||permits("one","one","test-device",status,1,1,true,true,false))throw new AssertionError("disabled or wrong role accepted");
    }
}
