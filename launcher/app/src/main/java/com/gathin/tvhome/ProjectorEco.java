package com.gathin.tvhome;

import android.content.Context;
final class ProjectorEco {
    static final String KEY = "projector_eco";

    static boolean enabled(Context context) {
        return context.getSharedPreferences(Config.SETTINGS_NAME, Context.MODE_PRIVATE)
                .getBoolean(KEY, true);
    }

}
