package com.gathin.tvhome;

import android.content.Context;
import java.io.File;
import java.util.ArrayList;
import java.util.List;

final class ProjectorEco {
    static final String KEY = "projector_eco";

    static boolean enabled(Context context) {
        return context.getSharedPreferences(Config.SETTINGS_NAME, Context.MODE_PRIVATE)
                .getBoolean(KEY, true);
    }

    static List<File> backgrounds(Context context, Config config, boolean eco) {
        List<File> files = new ArrayList<>(WallpaperPacks.getActiveFiles(context, config));
        if (eco) files.removeIf(WallpaperPacks::isVideoFile);
        return files;
    }
}
