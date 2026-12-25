/// Envoie une notification système native si activé dans les paramètres.
/// Ne propage jamais d'erreur critique si le service de notification OS est absent.
pub fn send_notification(enabled: bool, title: &str, body: &str) {
    if !enabled {
        return;
    }
    let _ = notify_rust::Notification::new()
        .summary(title)
        .body(body)
        .appname("LocalForge Toolbox")
        .show();
}
