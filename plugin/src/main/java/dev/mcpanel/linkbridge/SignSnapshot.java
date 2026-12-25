package dev.mcpanel.linkbridge;

import java.util.ArrayList;
import java.util.List;
import net.kyori.adventure.text.Component;

public final class SignSnapshot {
    public final List<Component> frontLines;
    public final List<Component> backLines;
    public final org.bukkit.DyeColor frontColor;
    public final org.bukkit.DyeColor backColor;
    public final boolean frontGlowing;
    public final boolean backGlowing;
    public final boolean waxed;

    public SignSnapshot(
            List<Component> frontLines,
            List<Component> backLines,
            org.bukkit.DyeColor frontColor,
            org.bukkit.DyeColor backColor,
            boolean frontGlowing,
            boolean backGlowing,
            boolean waxed) {
        this.frontLines = frontLines;
        this.backLines = backLines;
        this.frontColor = frontColor;
        this.backColor = backColor;
        this.frontGlowing = frontGlowing;
        this.backGlowing = backGlowing;
        this.waxed = waxed;
    }

    public static SignSnapshot from(org.bukkit.block.Sign sign) {
        var front = sign.getSide(org.bukkit.block.sign.Side.FRONT);
        var back = sign.getSide(org.bukkit.block.sign.Side.BACK);
        return new SignSnapshot(
            new ArrayList<>(front.lines()),
            new ArrayList<>(back.lines()),
            front.getColor(),
            back.getColor(),
            front.isGlowingText(),
            back.isGlowingText(),
            sign.isWaxed()
        );
    }

    public void applyTo(org.bukkit.block.Sign sign) {
        var front = sign.getSide(org.bukkit.block.sign.Side.FRONT);
        for (int i = 0; i < Math.min(4, frontLines.size()); i++) {
            front.line(i, frontLines.get(i));
        }
        if (frontColor != null) front.setColor(frontColor);
        front.setGlowingText(frontGlowing);

        var back = sign.getSide(org.bukkit.block.sign.Side.BACK);
        for (int i = 0; i < Math.min(4, backLines.size()); i++) {
            back.line(i, backLines.get(i));
        }
        if (backColor != null) back.setColor(backColor);
        back.setGlowingText(backGlowing);

        sign.setWaxed(waxed);
    }
}
