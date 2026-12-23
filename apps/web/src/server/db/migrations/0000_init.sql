CREATE TABLE "attempts" (
	"id" text NOT NULL,
	"user_id" uuid NOT NULL,
	"challenge_id" text NOT NULL,
	"mode_id" text NOT NULL,
	"graph" jsonb NOT NULL,
	"content_hash" text NOT NULL,
	"engine_version" text NOT NULL,
	"hints_used" integer NOT NULL,
	"claimed" jsonb NOT NULL,
	"verified" jsonb,
	"status" text NOT NULL,
	"reject_code" text,
	"claim_matched" boolean,
	"passed" boolean DEFAULT false NOT NULL,
	"score" integer,
	"stars" smallint,
	"cost_per_month" double precision,
	"p95" double precision,
	"created_at" bigint NOT NULL,
	"received_at" timestamp with time zone DEFAULT now() NOT NULL,
	"seq" bigserial NOT NULL,
	CONSTRAINT "attempts_user_id_id_pk" PRIMARY KEY("user_id","id"),
	CONSTRAINT "attempts_status" CHECK ("attempts"."status" in ('verified', 'rejected', 'stale'))
);
--> statement-breakpoint
CREATE TABLE "designs" (
	"id" uuid NOT NULL,
	"user_id" uuid NOT NULL,
	"name" text NOT NULL,
	"design" jsonb,
	"format_version" integer NOT NULL,
	"created_at" bigint NOT NULL,
	"updated_at" bigint NOT NULL,
	"revision" integer DEFAULT 1 NOT NULL,
	"deleted" boolean DEFAULT false NOT NULL,
	"deleted_at" timestamp with time zone,
	"seq" bigserial NOT NULL,
	CONSTRAINT "designs_user_id_id_pk" PRIMARY KEY("user_id","id"),
	CONSTRAINT "designs_tombstone" CHECK (("designs"."deleted" and "designs"."design" is null) or (not "designs"."deleted" and "designs"."design" is not null))
);
--> statement-breakpoint
CREATE TABLE "identities" (
	"user_id" uuid NOT NULL,
	"provider" text NOT NULL,
	"subject" text NOT NULL,
	"created_at" timestamp with time zone DEFAULT now() NOT NULL,
	CONSTRAINT "identities_provider_subject_pk" PRIMARY KEY("provider","subject"),
	CONSTRAINT "identities_provider" CHECK ("identities"."provider" in ('google', 'github', 'test'))
);
--> statement-breakpoint
CREATE TABLE "leaderboard_best" (
	"user_id" uuid NOT NULL,
	"challenge_id" text NOT NULL,
	"mode_id" text NOT NULL,
	"attempt_id" text NOT NULL,
	"cost_per_month" double precision NOT NULL,
	"p95" double precision NOT NULL,
	"stars" smallint NOT NULL,
	"achieved_at" timestamp with time zone NOT NULL,
	"engine_version" text NOT NULL,
	"content_hash" text NOT NULL,
	"stale" boolean DEFAULT false NOT NULL,
	CONSTRAINT "leaderboard_best_user_id_challenge_id_mode_id_pk" PRIMARY KEY("user_id","challenge_id","mode_id")
);
--> statement-breakpoint
CREATE TABLE "local_credentials" (
	"user_id" uuid PRIMARY KEY NOT NULL,
	"username" text NOT NULL,
	"password_hash" text NOT NULL,
	"updated_at" timestamp with time zone DEFAULT now() NOT NULL
);
--> statement-breakpoint
CREATE TABLE "progress_events" (
	"id" uuid NOT NULL,
	"user_id" uuid NOT NULL,
	"type" text NOT NULL,
	"subject_id" text NOT NULL,
	"cause" text NOT NULL,
	"payload" jsonb NOT NULL,
	"occurred_at" bigint NOT NULL,
	"received_at" timestamp with time zone DEFAULT now() NOT NULL,
	"seq" bigserial NOT NULL,
	CONSTRAINT "progress_events_user_id_id_pk" PRIMARY KEY("user_id","id"),
	CONSTRAINT "progress_events_type" CHECK ("progress_events"."type" in ('lesson', 'challenge', 'levelReview', 'lastLesson'))
);
--> statement-breakpoint
CREATE TABLE "rate_limits" (
	"key" text PRIMARY KEY NOT NULL,
	"window_start" timestamp with time zone NOT NULL,
	"count" integer NOT NULL
);
--> statement-breakpoint
CREATE TABLE "sessions" (
	"token_hash" text PRIMARY KEY NOT NULL,
	"user_id" uuid NOT NULL,
	"created_at" timestamp with time zone DEFAULT now() NOT NULL,
	"expires_at" timestamp with time zone NOT NULL,
	"absolute_expires_at" timestamp with time zone NOT NULL,
	"last_seen_at" timestamp with time zone DEFAULT now() NOT NULL
);
--> statement-breakpoint
CREATE TABLE "tutor_budget" (
	"month" text PRIMARY KEY NOT NULL,
	"cap_micro_usd" bigint NOT NULL,
	"spent_micro_usd" bigint DEFAULT 0 NOT NULL,
	"reserved_micro_usd" bigint DEFAULT 0 NOT NULL,
	CONSTRAINT "tutor_budget_nonneg" CHECK ("tutor_budget"."spent_micro_usd" >= 0 and "tutor_budget"."reserved_micro_usd" >= 0)
);
--> statement-breakpoint
CREATE TABLE "tutor_usage" (
	"user_id" uuid NOT NULL,
	"day" date NOT NULL,
	"requests" integer DEFAULT 0 NOT NULL,
	"input_tokens" bigint DEFAULT 0 NOT NULL,
	"cached_input_tokens" bigint DEFAULT 0 NOT NULL,
	"output_tokens" bigint DEFAULT 0 NOT NULL,
	"cost_micro_usd" bigint DEFAULT 0 NOT NULL,
	CONSTRAINT "tutor_usage_user_id_day_pk" PRIMARY KEY("user_id","day")
);
--> statement-breakpoint
CREATE TABLE "users" (
	"id" uuid PRIMARY KEY DEFAULT gen_random_uuid() NOT NULL,
	"display_name" text NOT NULL,
	"handle" text NOT NULL,
	"locale" text DEFAULT 'vi' NOT NULL,
	"role" text DEFAULT 'member' NOT NULL,
	"leaderboard_opt_in" boolean DEFAULT false NOT NULL,
	"created_at" timestamp with time zone DEFAULT now() NOT NULL,
	CONSTRAINT "users_role" CHECK ("users"."role" in ('member', 'admin')),
	CONSTRAINT "users_locale" CHECK ("users"."locale" in ('vi', 'en')),
	CONSTRAINT "users_handle_shape" CHECK ("users"."handle" ~ '^[A-Za-z0-9-]{3,24}$'),
	CONSTRAINT "users_display_name_len" CHECK (char_length("users"."display_name") between 1 and 60)
);
--> statement-breakpoint
ALTER TABLE "attempts" ADD CONSTRAINT "attempts_user_id_users_id_fk" FOREIGN KEY ("user_id") REFERENCES "public"."users"("id") ON DELETE cascade ON UPDATE no action;--> statement-breakpoint
ALTER TABLE "designs" ADD CONSTRAINT "designs_user_id_users_id_fk" FOREIGN KEY ("user_id") REFERENCES "public"."users"("id") ON DELETE cascade ON UPDATE no action;--> statement-breakpoint
ALTER TABLE "identities" ADD CONSTRAINT "identities_user_id_users_id_fk" FOREIGN KEY ("user_id") REFERENCES "public"."users"("id") ON DELETE cascade ON UPDATE no action;--> statement-breakpoint
ALTER TABLE "leaderboard_best" ADD CONSTRAINT "leaderboard_best_user_id_users_id_fk" FOREIGN KEY ("user_id") REFERENCES "public"."users"("id") ON DELETE cascade ON UPDATE no action;--> statement-breakpoint
ALTER TABLE "local_credentials" ADD CONSTRAINT "local_credentials_user_id_users_id_fk" FOREIGN KEY ("user_id") REFERENCES "public"."users"("id") ON DELETE cascade ON UPDATE no action;--> statement-breakpoint
ALTER TABLE "progress_events" ADD CONSTRAINT "progress_events_user_id_users_id_fk" FOREIGN KEY ("user_id") REFERENCES "public"."users"("id") ON DELETE cascade ON UPDATE no action;--> statement-breakpoint
ALTER TABLE "sessions" ADD CONSTRAINT "sessions_user_id_users_id_fk" FOREIGN KEY ("user_id") REFERENCES "public"."users"("id") ON DELETE cascade ON UPDATE no action;--> statement-breakpoint
ALTER TABLE "tutor_usage" ADD CONSTRAINT "tutor_usage_user_id_users_id_fk" FOREIGN KEY ("user_id") REFERENCES "public"."users"("id") ON DELETE cascade ON UPDATE no action;--> statement-breakpoint
CREATE INDEX "attempts_user_challenge" ON "attempts" USING btree ("user_id","challenge_id","mode_id","received_at");--> statement-breakpoint
CREATE UNIQUE INDEX "designs_user_seq" ON "designs" USING btree ("user_id","seq");--> statement-breakpoint
CREATE INDEX "identities_user" ON "identities" USING btree ("user_id");--> statement-breakpoint
CREATE INDEX "leaderboard_best_rank" ON "leaderboard_best" USING btree ("challenge_id","mode_id","cost_per_month","p95","achieved_at");--> statement-breakpoint
CREATE UNIQUE INDEX "local_credentials_username_lower" ON "local_credentials" USING btree (lower("username"));--> statement-breakpoint
CREATE UNIQUE INDEX "progress_events_user_seq" ON "progress_events" USING btree ("user_id","seq");--> statement-breakpoint
CREATE INDEX "rate_limits_window" ON "rate_limits" USING btree ("window_start");--> statement-breakpoint
CREATE INDEX "sessions_user" ON "sessions" USING btree ("user_id");--> statement-breakpoint
CREATE INDEX "sessions_expires" ON "sessions" USING btree ("expires_at");--> statement-breakpoint
CREATE UNIQUE INDEX "users_handle_lower" ON "users" USING btree (lower("handle"));