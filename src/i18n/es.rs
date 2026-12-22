use super::Strings;

pub(super) const STRINGS: Strings = Strings {
    // Window caption buttons
    win_minimize: "Minimizar",
    win_maximize: "Maximizar",
    win_restore: "Restaurar",
    win_close: "Cerrar",

    // Toolbar tooltips
    tip_toggle_library: "Mostrar u ocultar librería (Tab)",
    tip_menu: "Menú",
    tip_slider_horizontal: "Slider horizontal (Espacio)",
    tip_slider_vertical: "Slider vertical (Espacio)",
    tip_swap_images: "Invertir imagen A y B (S)",
    tip_center_slider: "Centrar slider al 50% (5)",
    tip_zoom_out: "Alejar (-)",
    tip_zoom_reset: "Restablecer zoom al 100% (R / 0)",
    tip_zoom_in: "Acercar (+)",
    tip_toggle_labels: "Mostrar u ocultar etiquetas A y B (L)",
    tip_fullscreen_enter: "Pantalla completa (F11)",
    tip_fullscreen_exit: "Salir de pantalla completa (F11 / Esc)",

    // Menu popup
    menu_version: "Versión",
    menu_check_updates: "Buscar actualizaciones",
    menu_checking_updates: "Buscando...",
    menu_up_to_date: "Al día",
    menu_download_update: "Descargar actualización",
    menu_downloading_update: "Descargando...",
    menu_restart_to_update: "Reiniciar para actualizar",
    menu_update_retry: "Reintentar",
    menu_auto_hide_bars: "Ocultar barras automáticamente",
    menu_remember_window: "Recordar tamaño de ventana",
    menu_remember_folders: "Recordar carpetas",
    menu_remember_images: "Recordar imágenes",
    menu_language: "Idioma",

    // Updater tooltips & errors
    tip_update_available_prefix: "Actualización disponible",
    tip_update_click_download: "Clic para descargar",
    tip_update_downloading_prefix: "Descargando",
    tip_update_ready_word: "lista",
    tip_update_click_restart: "Clic para reiniciar y actualizar",
    tip_update_failed_prefix: "Error al actualizar",
    tip_update_click_retry: "Clic para reintentar",
    err_update_network_prefix: "No se pudo buscar actualizaciones",
    err_update_download_prefix: "Error al descargar actualización",
    err_update_checksum: "El archivo descargado no coincide con SHA-256",
    err_update_no_asset: "No hay versión disponible para esta plataforma",
    err_update_install_prefix: "No se pudo instalar la actualización",

    // Sidebar / Library
    sidebar_library: "LIBRERÍA",
    btn_open: "Abrir",
    tip_add_folder_shortcut: "Agregar otra carpeta a la librería (O)",
    tip_reload_folders: "Recargar todas las carpetas",
    chip_all: "Todas",
    tip_show_all_folders: "Mostrar imágenes de todas las carpetas",
    tip_add_another_folder: "Agregar otra carpeta",
    folder_count_one: "imagen",
    folder_count_many: "imágenes",
    folder_chip_hint: "Clic para filtrar · x para quitar",
    search_placeholder: "Filtrar imágenes...",
    tip_clear_filter: "Limpiar filtro",
    empty_no_images: "No se encontraron imágenes.",
    empty_no_filter_results: "Sin resultados para el filtro.",
    thumb_error: "Error",
    thumb_folder_label: "Carpeta",

    // Canvas
    canvas_no_image_a: "Sin imagen A",
    canvas_no_image_b: "Sin imagen B",
    canvas_loading_image: "Cargando imagen...",

    // Status bar
    status_loading: "Cargando...",
    status_empty: "Vacío",
    status_diff_res: "Distinta res.",
    status_split: "División",

    // Dialogs, drag-and-drop, clipboard, and errors
    dialog_add_folders: "Agregar carpeta(s) a la librería",
    drop_overlay_hint: "Soltá carpetas o imágenes para agregar a la librería",
    err_invalid_clipboard: "No se encontró una carpeta o imagen válida en el portapapeles",
    err_read_folder_prefix: "No se pudo leer la carpeta",
    err_open_file_prefix: "Error al abrir archivo",
    err_unrecognized_format_prefix: "Formato no reconocido",
    err_decode_image_prefix: "Error al decodificar imagen",
};
