use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Lang {
    #[default]
    En,
    Ar,
    Fr,
    Es,
    De,
    Pt,
    Tr,
    Ru,
    Zh,
}

impl Lang {
    pub const ALL: &'static [Lang] = &[
        Lang::En,
        Lang::Ar,
        Lang::Fr,
        Lang::Es,
        Lang::De,
        Lang::Pt,
        Lang::Tr,
        Lang::Ru,
        Lang::Zh,
    ];

    pub fn code(self) -> &'static str {
        match self {
            Lang::En => "en",
            Lang::Ar => "ar",
            Lang::Fr => "fr",
            Lang::Es => "es",
            Lang::De => "de",
            Lang::Pt => "pt",
            Lang::Tr => "tr",
            Lang::Ru => "ru",
            Lang::Zh => "zh",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Lang::En => "English",
            Lang::Ar => "العربية",
            Lang::Fr => "Français",
            Lang::Es => "Español",
            Lang::De => "Deutsch",
            Lang::Pt => "Português",
            Lang::Tr => "Türkçe",
            Lang::Ru => "Русский",
            Lang::Zh => "中文",
        }
    }
}

pub fn tr(lang: Lang, key: &str) -> &'static str {
    match (lang, key) {
        // Toolbar
        (Lang::En, "add_url") => "+ Add URL",
        (Lang::Ar, "add_url") => "+ إضافة رابط",
        (Lang::Fr, "add_url") => "+ Ajouter URL",
        (Lang::Es, "add_url") => "+ Añadir URL",
        (Lang::De, "add_url") => "+ URL",
        (Lang::Pt, "add_url") => "+ Adicionar URL",
        (Lang::Tr, "add_url") => "+ URL Ekle",
        (Lang::Ru, "add_url") => "+ URL",
        (Lang::Zh, "add_url") => "+ 添加链接",

        (Lang::En, "add_torrent") => "+ Torrent",
        (Lang::Ar, "add_torrent") => "+ تورنت",
        (Lang::Fr, "add_torrent") => "+ Torrent",
        (Lang::Es, "add_torrent") => "+ Torrent",
        (Lang::De, "add_torrent") => "+ Torrent",
        (Lang::Pt, "add_torrent") => "+ Torrent",
        (Lang::Tr, "add_torrent") => "+ Torrent",
        (Lang::Ru, "add_torrent") => "+ Торрент",
        (Lang::Zh, "add_torrent") => "+ 种子",

        (Lang::En, "select_all") => "All",
        (Lang::Ar, "select_all") => "الكل",
        (Lang::Fr, "select_all") => "Tout",
        (Lang::Es, "select_all") => "Todo",
        (Lang::De, "select_all") => "Alle",
        (Lang::Pt, "select_all") => "Tudo",
        (Lang::Tr, "select_all") => "Tümü",
        (Lang::Ru, "select_all") => "Все",
        (Lang::Zh, "select_all") => "全选",

        (Lang::En, "select_none") => "None",
        (Lang::Ar, "select_none") => "لا شيء",
        (Lang::Fr, "select_none") => "Aucun",
        (Lang::Es, "select_none") => "Nada",
        (Lang::De, "select_none") => "Keine",
        (Lang::Pt, "select_none") => "Nenhum",
        (Lang::Tr, "select_none") => "Hiçbiri",
        (Lang::Ru, "select_none") => "Снять",
        (Lang::Zh, "select_none") => "取消",

        (Lang::En, "resume") => "Resume",
        (Lang::Ar, "resume") => "استئناف",
        (Lang::Fr, "resume") => "Reprendre",
        (Lang::Es, "resume") => "Reanudar",
        (Lang::De, "resume") => "Fortsetzen",
        (Lang::Pt, "resume") => "Retomar",
        (Lang::Tr, "resume") => "Devam",
        (Lang::Ru, "resume") => "Продолжить",
        (Lang::Zh, "resume") => "继续",

        (Lang::En, "pause") => "Pause",
        (Lang::Ar, "pause") => "إيقاف",
        (Lang::Fr, "pause") => "Pause",
        (Lang::Es, "pause") => "Pausar",
        (Lang::De, "pause") => "Pause",
        (Lang::Pt, "pause") => "Pausar",
        (Lang::Tr, "pause") => "Duraklat",
        (Lang::Ru, "pause") => "Пауза",
        (Lang::Zh, "pause") => "暂停",

        (Lang::En, "delete") => "Delete",
        (Lang::Ar, "delete") => "حذف",
        (Lang::Fr, "delete") => "Supprimer",
        (Lang::Es, "delete") => "Eliminar",
        (Lang::De, "delete") => "Löschen",
        (Lang::Pt, "delete") => "Excluir",
        (Lang::Tr, "delete") => "Sil",
        (Lang::Ru, "delete") => "Удалить",
        (Lang::Zh, "delete") => "删除",

        (Lang::En, "folder") => "Folder",
        (Lang::Ar, "folder") => "المجلد",
        (Lang::Fr, "folder") => "Dossier",
        (Lang::Es, "folder") => "Carpeta",
        (Lang::De, "folder") => "Ordner",
        (Lang::Pt, "folder") => "Pasta",
        (Lang::Tr, "folder") => "Klasör",
        (Lang::Ru, "folder") => "Папка",
        (Lang::Zh, "folder") => "文件夹",

        // Sidebar Categories
        (Lang::En, "cat_all") => "All Downloads",
        (Lang::Ar, "cat_all") => "كل التحميلات",
        (Lang::Fr, "cat_all") => "Tous",
        (Lang::Es, "cat_all") => "Todas",
        (Lang::De, "cat_all") => "Alle",
        (Lang::Pt, "cat_all") => "Todos",
        (Lang::Tr, "cat_all") => "Tümü",
        (Lang::Ru, "cat_all") => "Все загрузки",
        (Lang::Zh, "cat_all") => "全部下载",

        (Lang::En, "cat_active") => "Active",
        (Lang::Ar, "cat_active") => "النشطة",
        (Lang::Fr, "cat_active") => "Actifs",
        (Lang::Es, "cat_active") => "Activas",
        (Lang::De, "cat_active") => "Aktiv",
        (Lang::Pt, "cat_active") => "Ativos",
        (Lang::Tr, "cat_active") => "Aktif",
        (Lang::Ru, "cat_active") => "Активные",
        (Lang::Zh, "cat_active") => "进行中",

        (Lang::En, "cat_torrents") => "Torrents",
        (Lang::Ar, "cat_torrents") => "التورنت",
        (Lang::Fr, "cat_torrents") => "Torrents",
        (Lang::Es, "cat_torrents") => "Torrents",
        (Lang::De, "cat_torrents") => "Torrents",
        (Lang::Pt, "cat_torrents") => "Torrents",
        (Lang::Tr, "cat_torrents") => "Torrentler",
        (Lang::Ru, "cat_torrents") => "Торренты",
        (Lang::Zh, "cat_torrents") => "种子任务",

        (Lang::En, "cat_paused") => "Paused",
        (Lang::Ar, "cat_paused") => "متوقفة",
        (Lang::Fr, "cat_paused") => "En pause",
        (Lang::Es, "cat_paused") => "Pausadas",
        (Lang::De, "cat_paused") => "Pausiert",
        (Lang::Pt, "cat_paused") => "Pausados",
        (Lang::Tr, "cat_paused") => "Duraklatıldı",
        (Lang::Ru, "cat_paused") => "На паузе",
        (Lang::Zh, "cat_paused") => "已暂停",

        (Lang::En, "cat_completed") => "Completed",
        (Lang::Ar, "cat_completed") => "مكتملة",
        (Lang::Fr, "cat_completed") => "Terminés",
        (Lang::Es, "cat_completed") => "Completadas",
        (Lang::De, "cat_completed") => "Fertig",
        (Lang::Pt, "cat_completed") => "Concluídos",
        (Lang::Tr, "cat_completed") => "Tamamlandı",
        (Lang::Ru, "cat_completed") => "Завершены",
        (Lang::Zh, "cat_completed") => "已完成",

        (Lang::En, "cat_errors") => "Errors",
        (Lang::Ar, "cat_errors") => "أخطاء",
        (Lang::Fr, "cat_errors") => "Erreurs",
        (Lang::Es, "cat_errors") => "Errores",
        (Lang::De, "cat_errors") => "Fehler",
        (Lang::Pt, "cat_errors") => "Erros",
        (Lang::Tr, "cat_errors") => "Hatalar",
        (Lang::Ru, "cat_errors") => "Ошибки",
        (Lang::Zh, "cat_errors") => "错误",

        // Settings Card
        (Lang::En, "bg_startup") => "Background & Startup",
        (Lang::Ar, "bg_startup") => "الخلفية وبدء التشغيل",
        (Lang::Fr, "bg_startup") => "Arrière-plan & Démarrage",
        (Lang::Es, "bg_startup") => "Segundo plano e inicio",
        (Lang::De, "bg_startup") => "Hintergrund & Start",
        (Lang::Pt, "bg_startup") => "Segundo plano e início",
        (Lang::Tr, "bg_startup") => "Arka Plan ve Başlangıç",
        (Lang::Ru, "bg_startup") => "Фон и автозапуск",
        (Lang::Zh, "bg_startup") => "后台与启动",

        (Lang::En, "keep_tray") => "Keep in Tray on Close",
        (Lang::Ar, "keep_tray") => "البقاء في الخلفية عند الإغلاق",
        (Lang::Fr, "keep_tray") => "Réduire dans la barre",
        (Lang::Es, "keep_tray") => "Mantener en bandeja",
        (Lang::De, "keep_tray") => "Im Tray behalten",
        (Lang::Pt, "keep_tray") => "Manter na bandeja",
        (Lang::Tr, "keep_tray") => "Tepside tut",
        (Lang::Ru, "keep_tray") => "Сворачивать в трей",
        (Lang::Zh, "keep_tray") => "关闭时最小化到托盘",

        (Lang::En, "clipboard_mon") => "Clipboard Monitor",
        (Lang::Ar, "clipboard_mon") => "مراقبة الحافظة",
        (Lang::Fr, "clipboard_mon") => "Surveiller le presse-papiers",
        (Lang::Es, "clipboard_mon") => "Monitor de portapapeles",
        (Lang::De, "clipboard_mon") => "Zwischenablage prüfen",
        (Lang::Pt, "clipboard_mon") => "Monitorar área de transf.",
        (Lang::Tr, "clipboard_mon") => "Pano izleyicisi",
        (Lang::Ru, "clipboard_mon") => "Монитор буфера обмена",
        (Lang::Zh, "clipboard_mon") => "剪贴板监控",

        (Lang::En, "notifications") => "Desktop Notifications",
        (Lang::Ar, "notifications") => "إشعارات سطح المكتب",
        (Lang::Fr, "notifications") => "Notifications bureau",
        (Lang::Es, "notifications") => "Notificaciones",
        (Lang::De, "notifications") => "Benachrichtigungen",
        (Lang::Pt, "notifications") => "Notificações",
        (Lang::Tr, "notifications") => "Masaüstü bildirimleri",
        (Lang::Ru, "notifications") => "Уведомления",
        (Lang::Zh, "notifications") => "桌面通知",

        (Lang::En, "confirm_dl") => "Confirm Before Download",
        (Lang::Ar, "confirm_dl") => "الموافقة قبل التحميل",
        (Lang::Fr, "confirm_dl") => "Confirmer avant téléch.",
        (Lang::Es, "confirm_dl") => "Confirmar antes de bajar",
        (Lang::De, "confirm_dl") => "Vor Download bestätigen",
        (Lang::Pt, "confirm_dl") => "Confirmar antes de baixar",
        (Lang::Tr, "confirm_dl") => "İndirmeden önce onayla",
        (Lang::Ru, "confirm_dl") => "Подтверждать загрузку",
        (Lang::Zh, "confirm_dl") => "下载前确认",

        (Lang::En, "quit_all") => "Quit Completely",
        (Lang::Ar, "quit_all") => "إغلاق نهائي",
        (Lang::Fr, "quit_all") => "Quitter",
        (Lang::Es, "quit_all") => "Salir",
        (Lang::De, "quit_all") => "Beenden",
        (Lang::Pt, "quit_all") => "Sair",
        (Lang::Tr, "quit_all") => "Tamamen çık",
        (Lang::Ru, "quit_all") => "Выход",
        (Lang::Zh, "quit_all") => "完全退出",

        (Lang::En, "search_hint") => "Filter downloads by filename or URL...",
        (Lang::Ar, "search_hint") => "ابحث بالاسم أو الرابط...",
        (Lang::Fr, "search_hint") => "Filtrer par nom ou URL...",
        (Lang::Es, "search_hint") => "Filtrar por nombre o URL...",
        (Lang::De, "search_hint") => "Nach Name oder URL filtern...",
        (Lang::Pt, "search_hint") => "Filtrar por nome ou URL...",
        (Lang::Tr, "search_hint") => "Dosya adı veya URL ile filtrele...",
        (Lang::Ru, "search_hint") => "Поиск по имени или URL...",
        (Lang::Zh, "search_hint") => "按文件名或链接筛选...",

        (Lang::En, "empty_list") => "No downloads yet. Click '+ Add URL' or download from your browser.",
        (Lang::Ar, "empty_list") => "لا توجد تحميلات بعد. اضغط '+ إضافة رابط' أو حمّل من المتصفح.",
        (Lang::Fr, "empty_list") => "Aucun téléchargement. Cliquez sur '+ Ajouter URL'.",
        (Lang::Es, "empty_list") => "Aún no hay descargas. Pulsa '+ Añadir URL'.",
        (Lang::De, "empty_list") => "Noch keine Downloads. Klicke auf '+ URL'.",
        (Lang::Pt, "empty_list") => "Nenhum download ainda. Clique em '+ Adicionar URL'.",
        (Lang::Tr, "empty_list") => "Henüz indirme yok. '+ URL Ekle'ye tıklayın.",
        (Lang::Ru, "empty_list") => "Пока нет загрузок. Нажмите '+ URL'.",
        (Lang::Zh, "empty_list") => "暂无下载任务，请点击 '+ 添加链接'。",

        (Lang::En, "cancel") => "Cancel",
        (Lang::Ar, "cancel") => "إلغاء",
        (Lang::Fr, "cancel") => "Annuler",
        (Lang::Es, "cancel") => "Cancelar",
        (Lang::De, "cancel") => "Abbrechen",
        (Lang::Pt, "cancel") => "Cancelar",
        (Lang::Tr, "cancel") => "İptal",
        (Lang::Ru, "cancel") => "Отмена",
        (Lang::Zh, "cancel") => "取消",

        (Lang::En, "start_dl") => "Start Download",
        (Lang::Ar, "start_dl") => "بدء التحميل",
        (Lang::Fr, "start_dl") => "Démarrer",
        (Lang::Es, "start_dl") => "Iniciar",
        (Lang::De, "start_dl") => "Starten",
        (Lang::Pt, "start_dl") => "Iniciar",
        (Lang::Tr, "start_dl") => "Başlat",
        (Lang::Ru, "start_dl") => "Начать",
        (Lang::Zh, "start_dl") => "开始下载",

        _ => "",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_all_languages_have_core_keys() {
        let keys = [
            "add_url", "add_torrent", "select_all", "resume", "pause", "delete",
            "folder", "cat_all", "cat_active", "cat_torrents", "cat_paused",
            "cat_completed", "cat_errors", "bg_startup", "keep_tray",
            "clipboard_mon", "notifications", "confirm_dl", "quit_all",
            "search_hint", "empty_list", "cancel", "start_dl",
        ];
        for &lang in Lang::ALL {
            for key in keys {
                assert!(
                    !tr(lang, key).is_empty(),
                    "Missing translation for {:?} / {}",
                    lang,
                    key
                );
            }
        }
    }
}
