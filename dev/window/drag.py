# A window whose whole face can be dragged; it hands over the files named after it.
import sys, gi
gi.require_version('Gtk', '3.0')
from gi.repository import Gtk, Gdk
w = Gtk.Window(type=Gtk.WindowType.POPUP); w.set_default_size(120, 100); w.move(0, 0); b = Gtk.EventBox(); w.add(b)
b.drag_source_set(Gdk.ModifierType.BUTTON1_MASK, [Gtk.TargetEntry.new('text/uri-list', 0, 0)], Gdk.DragAction.COPY)
b.connect('drag-data-get', lambda s, c, d, i, t: (d.set_uris(['file://' + f for f in sys.argv[1:]]), print('given', flush=True)))
b.connect('drag-end', lambda *a: Gtk.main_quit()); w.show_all(); Gtk.main()
