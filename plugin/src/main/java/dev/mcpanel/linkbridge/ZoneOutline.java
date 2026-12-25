package dev.mcpanel.linkbridge;

import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.TreeSet;

/** The outline of several squares taken together, for drawing joined cores as one zone. */
public final class ZoneOutline {

    /** Edges of a square in blocks; the second corner is not part of it. */
    public record Box(int minX, int minZ, int maxX, int maxZ) {
        boolean covers(int x, int z) { return x >= minX && x < maxX && z >= minZ && z < maxZ; }
    }
    public record Point(int x, int z) {}
    /** One connected area: the line around it and around everything cut out of it. */
    public record Area(List<Point> outer, List<List<Point>> holes) {}

    private ZoneOutline() {}

    /** Everything covered by at least one box, without the part covered by {@code cut} (may be null). */
    public static List<Area> of(List<Box> boxes, Box cut) {
        TreeSet<Integer> xs = new TreeSet<>();
        TreeSet<Integer> zs = new TreeSet<>();
        List<Box> all = new ArrayList<>(boxes);
        if (cut != null) all.add(cut);
        for (Box box : all) {
            xs.add(box.minX()); xs.add(box.maxX());
            zs.add(box.minZ()); zs.add(box.maxZ());
        }
        int[] x = xs.stream().mapToInt(Integer::intValue).toArray();
        int[] z = zs.stream().mapToInt(Integer::intValue).toArray();
        boolean[][] inside = new boolean[x.length + 1][z.length + 1];
        for (int i = 0; i + 1 < x.length; i++) {
            for (int j = 0; j + 1 < z.length; j++) {
                final int cx = x[i];
                final int cz = z[j];
                inside[i + 1][j + 1] = (cut == null || !cut.covers(cx, cz)) && boxes.stream().anyMatch(box -> box.covers(cx, cz));
            }
        }
        // Every edge between covered and free land, walked with the covered land on the left.
        Map<Point, List<Point>> edges = new HashMap<>();
        for (int i = 0; i + 1 < x.length; i++) {
            for (int j = 0; j + 1 < z.length; j++) {
                if (!inside[i + 1][j + 1]) continue;
                Point a = new Point(x[i], z[j]);
                Point b = new Point(x[i + 1], z[j]);
                Point c = new Point(x[i + 1], z[j + 1]);
                Point d = new Point(x[i], z[j + 1]);
                if (!inside[i + 1][j]) edges.computeIfAbsent(a, key -> new ArrayList<>()).add(b);
                if (!inside[i + 2][j + 1]) edges.computeIfAbsent(b, key -> new ArrayList<>()).add(c);
                if (!inside[i + 1][j + 2]) edges.computeIfAbsent(c, key -> new ArrayList<>()).add(d);
                if (!inside[i][j + 1]) edges.computeIfAbsent(d, key -> new ArrayList<>()).add(a);
            }
        }
        List<Area> areas = new ArrayList<>();
        List<List<Point>> holes = new ArrayList<>();
        while (!edges.isEmpty()) {
            Point start = edges.keySet().iterator().next();
            List<Point> loop = new ArrayList<>();
            Point from = start;
            Point to = take(edges, from, null);
            while (true) {
                loop.add(from);
                if (to.equals(start)) break;
                Point next = take(edges, to, from);
                from = to;
                to = next;
            }
            loop = withoutStraightPoints(loop);
            if (area(loop) > 0) areas.add(new Area(loop, new ArrayList<>()));
            else holes.add(loop);
        }
        for (List<Point> hole : holes) {
            for (Area area : areas) {
                if (contains(area.outer(), hole)) { area.holes().add(hole); break; }
            }
        }
        return areas;
    }

    /** Where two areas touch at a corner there are two ways on: turning left stays on the same one. */
    private static Point take(Map<Point, List<Point>> edges, Point at, Point cameFrom) {
        List<Point> ways = edges.get(at);
        Point way = ways.getFirst();
        if (cameFrom != null && ways.size() > 1 && turn(cameFrom, at, way) < 0) way = ways.get(1);
        ways.remove(way);
        if (ways.isEmpty()) edges.remove(at);
        return way;
    }

    private static long turn(Point a, Point b, Point c) {
        return Long.signum((long) (b.x() - a.x()) * (c.z() - b.z()) - (long) (b.z() - a.z()) * (c.x() - b.x()));
    }

    private static List<Point> withoutStraightPoints(List<Point> loop) {
        List<Point> corners = new ArrayList<>();
        for (int i = 0; i < loop.size(); i++) {
            Point before = loop.get((i + loop.size() - 1) % loop.size());
            Point after = loop.get((i + 1) % loop.size());
            if (turn(before, loop.get(i), after) != 0) corners.add(loop.get(i));
        }
        return corners;
    }

    private static long area(List<Point> loop) {
        long twice = 0;
        for (int i = 0; i < loop.size(); i++) {
            Point a = loop.get(i);
            Point b = loop.get((i + 1) % loop.size());
            twice += (long) a.x() * b.z() - (long) b.x() * a.z();
        }
        return twice / 2;
    }

    /** Is the hole inside the outline? Tested at the middle of a block next to the hole's corner. */
    private static boolean contains(List<Point> outline, List<Point> hole) {
        double px = hole.stream().mapToInt(Point::x).min().orElse(0) + 0.5;
        int left = (int) Math.floor(px);
        double pz = hole.stream().filter(point -> point.x() == left).mapToInt(Point::z).min().orElse(0) + 0.5;
        boolean in = false;
        for (int i = 0; i < outline.size(); i++) {
            Point a = outline.get(i);
            Point b = outline.get((i + 1) % outline.size());
            if ((a.z() > pz) != (b.z() > pz) && px < a.x()) in = !in;
        }
        return in;
    }
}
