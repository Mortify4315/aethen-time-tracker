//! Bagian kecil dari gtk-layer-shell yang dipakai. Crate `gtk-layer-shell` masih terikat gtk 0.18, Tauri sudah 0.19.
use gtk::glib::translate::ToGlibPtr;
use gtk::{ffi, gdk};
use std::ffi::{c_char, c_int};

#[repr(C)]
#[derive(Clone, Copy)]
pub enum Edge {
    Left = 0,
    Top = 2,
    Bottom = 3,
}
const LAYER_TOP: c_int = 2;
const KEYBOARD_ON_DEMAND: c_int = 2;

#[link(name = "gtk-layer-shell")]
extern "C" {
    fn gtk_layer_is_supported() -> c_int;
    fn gtk_layer_init_for_window(w: *mut ffi::GtkWindow);
    fn gtk_layer_set_namespace(w: *mut ffi::GtkWindow, name: *const c_char);
    fn gtk_layer_set_layer(w: *mut ffi::GtkWindow, layer: c_int);
    fn gtk_layer_set_keyboard_mode(w: *mut ffi::GtkWindow, mode: c_int);
    fn gtk_layer_set_monitor(w: *mut ffi::GtkWindow, m: *mut gdk::ffi::GdkMonitor);
    fn gtk_layer_set_anchor(w: *mut ffi::GtkWindow, edge: Edge, on: c_int);
    fn gtk_layer_set_margin(w: *mut ffi::GtkWindow, edge: Edge, px: c_int);
}

fn ptr(w: &gtk::ApplicationWindow) -> *mut ffi::GtkWindow {
    let p: *mut ffi::GtkApplicationWindow = w.to_glib_none().0;
    p.cast()
}

pub fn supported() -> bool {
    unsafe { gtk_layer_is_supported() != 0 }
}

/// Harus dipanggil sebelum jendela di-realize.
pub fn init(w: &gtk::ApplicationWindow) {
    unsafe {
        gtk_layer_init_for_window(ptr(w));
        gtk_layer_set_namespace(ptr(w), c"aethen-timer".as_ptr());
        gtk_layer_set_layer(ptr(w), LAYER_TOP);
        gtk_layer_set_keyboard_mode(ptr(w), KEYBOARD_ON_DEMAND);
    }
}

pub fn place(w: &gtk::ApplicationWindow, m: &gdk::Monitor, edge: Edge, margin: i32) {
    unsafe {
        gtk_layer_set_monitor(ptr(w), m.to_glib_none().0);
        gtk_layer_set_anchor(ptr(w), edge, 1);
        gtk_layer_set_margin(ptr(w), edge, margin);
    }
}
