package main

import "testing"

func setBaseEnv(t *testing.T) {
	t.Helper()
	for k, v := range map[string]string{
		"BOT_NAME": "hub", "BOT_TOKEN": "1:x", "API_URL": "http://api:8080", "SERVICE_TOKEN": "s", "REDIS_URL": "redis://r",
	} {
		t.Setenv(k, v)
	}
}

func TestConfigDefaultsAreSafe(t *testing.T) {
	setBaseEnv(t)
	cfg, err := loadConfig()
	if err != nil {
		t.Fatal(err)
	}
	if cfg.TestEnv || len(cfg.AdminIDs) != 0 {
		t.Errorf("по умолчанию тестовая среда выключена, администраторов нет: %+v", cfg)
	}
	if cfg.isAdmin(1) {
		t.Error("без HUB_ADMIN_IDS никто не администратор")
	}
}

func TestConfigRequiresTheBasicVariables(t *testing.T) {
	setBaseEnv(t)
	t.Setenv("SERVICE_TOKEN", "")
	if _, err := loadConfig(); err == nil {
		t.Error("без SERVICE_TOKEN бот не должен стартовать")
	}
}

func TestConfigAdminsAndTestEnvironment(t *testing.T) {
	setBaseEnv(t)
	t.Setenv("HUB_ADMIN_IDS", " 900, 901 ,")
	t.Setenv("TELEGRAM_TEST_ENV", "true")
	cfg, err := loadConfig()
	if err != nil {
		t.Fatal(err)
	}
	if !cfg.TestEnv || !cfg.isAdmin(900) || !cfg.isAdmin(901) || cfg.isAdmin(902) {
		t.Errorf("%+v", cfg)
	}

	for _, bad := range []string{"abc", "-5", "0", "12x"} {
		t.Setenv("HUB_ADMIN_IDS", bad)
		if _, err := loadConfig(); err == nil {
			t.Errorf("HUB_ADMIN_IDS=%q должен отвергаться: иначе опечатка молча лишит или даст права", bad)
		}
	}
	t.Setenv("HUB_ADMIN_IDS", "")
	t.Setenv("TELEGRAM_TEST_ENV", "maybe")
	if _, err := loadConfig(); err == nil {
		t.Error("непонятное значение TELEGRAM_TEST_ENV должно быть ошибкой")
	}
}
