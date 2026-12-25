package dev.mcpanel.linkbridge;



final class EconomyCount {
    long seconds,kills,fish,crops,mined,smelted,wood,beds,privates,smeltedAny,ranching,starterProgress;
    long[] snapshot(){return new long[]{Math.min(86400,seconds),Math.min(10000,kills),Math.min(10000,fish),Math.min(10000,crops),Math.min(10000,mined),Math.min(10000,smelted),Math.min(10000,wood),Math.min(10000,beds),Math.min(10000,privates),Math.min(10000,smeltedAny),Math.min(10000,ranching),Math.min(10000,starterProgress)};}
    void subtract(long[] accepted){seconds-=accepted[0];kills-=accepted[1];fish-=accepted[2];crops-=accepted[3];mined-=accepted[4];smelted-=accepted[5];wood-=accepted[6];beds-=accepted[7];privates-=accepted[8];smeltedAny-=accepted[9];ranching-=accepted[10];starterProgress-=accepted[11];}
    boolean empty(){return seconds==0&&kills==0&&fish==0&&crops==0&&mined==0&&smelted==0&&wood==0&&beds==0&&privates==0&&smeltedAny==0&&ranching==0&&starterProgress==0;}
}
