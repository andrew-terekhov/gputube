// vptr: a minimal virtual pointer (wlr-virtual-pointer-unstable-v1) for driving apps in a test
// compositor. vptr click X Y [right|double] | vptr drag X1 Y1 X2 Y2 | vptr move X Y
// Coordinates are layout (logical) pixels; VPTR_W / VPTR_H give the layout size.
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>
#include <wayland-client.h>
#include "wlr-virtual-pointer-unstable-v1-client-protocol.h"
#define BTN_LEFT 0x110
#define BTN_RIGHT 0x111
static struct zwlr_virtual_pointer_manager_v1 *mgr;
static struct wl_seat *seat;
static void reg_global(void *d, struct wl_registry *r, uint32_t name, const char *iface, uint32_t v) {
    if (!strcmp(iface, zwlr_virtual_pointer_manager_v1_interface.name)) mgr = wl_registry_bind(r, name, &zwlr_virtual_pointer_manager_v1_interface, 1);
    else if (!strcmp(iface, wl_seat_interface.name)) seat = wl_registry_bind(r, name, &wl_seat_interface, 1);
}
static void reg_remove(void *d, struct wl_registry *r, uint32_t n) {}
static const struct wl_registry_listener rl = {reg_global, reg_remove};
static struct wl_display *dpy; static struct zwlr_virtual_pointer_v1 *p; static uint32_t W, H, t;
static void move(double x, double y) { zwlr_virtual_pointer_v1_motion_absolute(p, t++, (uint32_t)x, (uint32_t)y, W, H); zwlr_virtual_pointer_v1_frame(p); wl_display_roundtrip(dpy); }
static void btn(uint32_t b, int down) { zwlr_virtual_pointer_v1_button(p, t++, b, down); zwlr_virtual_pointer_v1_frame(p); wl_display_roundtrip(dpy); }
int main(int argc, char **argv) {
    if (argc < 4) { fprintf(stderr, "usage: vptr click X Y [right|double] | drag X1 Y1 X2 Y2 | move X Y\n"); return 2; }
    if (!getenv("VPTR_W") || !getenv("VPTR_H")) { fprintf(stderr, "set VPTR_W and VPTR_H\n"); return 2; }
    W = atoi(getenv("VPTR_W")); H = atoi(getenv("VPTR_H"));
    dpy = wl_display_connect(NULL); if (!dpy) return 1;
    struct wl_registry *r = wl_display_get_registry(dpy); wl_registry_add_listener(r, &rl, NULL); wl_display_roundtrip(dpy);
    if (!mgr) { fprintf(stderr, "no virtual pointer\n"); return 1; }
    p = zwlr_virtual_pointer_manager_v1_create_virtual_pointer(mgr, seat);
    double x = atof(argv[2]), y = atof(argv[3]);
    move(x, y); usleep(50000);
    if (!strcmp(argv[1], "click")) {
        const char *m = argc > 4 ? argv[4] : "";
        uint32_t b = !strcmp(m, "right") ? BTN_RIGHT : BTN_LEFT;
        int n = !strcmp(m, "double") ? 2 : 1;
        for (int i = 0; i < n; i++) { btn(b, 1); usleep(40000); btn(b, 0); usleep(80000); }
    } else if (!strcmp(argv[1], "drag") && argc >= 6) {
        double x2 = atof(argv[4]), y2 = atof(argv[5]);
        btn(BTN_LEFT, 1);
        for (int i = 1; i <= 20; i++) { move(x + (x2 - x) * i / 20, y + (y2 - y) * i / 20); usleep(15000); }
        btn(BTN_LEFT, 0);
    }
    usleep(50000);
    zwlr_virtual_pointer_v1_destroy(p); wl_display_roundtrip(dpy);
    return 0;
}
