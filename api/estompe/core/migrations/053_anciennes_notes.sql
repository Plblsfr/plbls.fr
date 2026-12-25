UPDATE changelog_entries SET updated_at = published_at, published_at = NULL
WHERE published_at <= '2026-12-05 12:00:00+00'
  AND concat_ws(' ', title, intro, array_to_string(new, ' '), array_to_string(improvements, ' '), array_to_string(fixes, ' '))
    ~* '\m(vous|votre|vos|estompe|bobyn|cairn|radarr|sonarr|replays?|streams?|codec|debug|débogage|push-to-talk|soundboard|alpha|esquisses|logs?)\M|@everyone|@here';
