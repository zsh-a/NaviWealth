use super::*;

/// Viewing an archived photo offline always works. Fetching the original
/// requires a deliberate tap, including from the conversation lightbox.
pub(crate) fn original_control(name: impl Fn() -> Option<String> + 'static) -> impl IntoElement {
    let current = computed(name);
    let downloaded = signal(None::<String>);
    let pending = signal(false);
    when(
        move || {
            current
                .get()
                .is_some_and(|n| downloaded.get().as_ref() != Some(&n) && photos::archived(&n))
        },
        move || {
            Btn::tonal()
                .label(|| copy("Download original", "下载原图").into())
                .busy(move || pending.get())
                .disabled(move || pending.get() || jobs::busy())
                .on_press(move || {
                    let Some(name) = current.get_untracked() else {
                        return;
                    };
                    pending.set(true);
                    tasks::spawn_app(async move {
                        match jobs::download(name.clone()).await {
                            Ok(()) => {
                                downloaded.try_set(Some(name));
                            }
                            Err(error) => crate::ui::toast::show_toast(failure_copy(error), None),
                        }
                        pending.try_set(false);
                    });
                })
        },
    )
}
