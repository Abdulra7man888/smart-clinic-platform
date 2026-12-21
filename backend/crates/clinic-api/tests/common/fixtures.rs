//! Isolated Database Fixture Factory for live PG16 integration tests.
//! Every fixture uses randomized UUIDv7 suffixes so tests run concurrently without collisions.

use super::{TestHarness, TEST_PASSWORD};
use chrono::{Datelike, Duration, NaiveDate, NaiveTime, Utc};
use uuid::Uuid;

pub struct ClinicFixture {
    pub clinic_id: Uuid,
    pub branch_id: Uuid,
    pub department_id: Uuid,
    pub room_id: Uuid,
    pub admin_user_id: Uuid,
    pub admin_email: String,
    pub receptionist_user_id: Uuid,
    pub receptionist_email: String,
    pub doctor_user_id: Uuid,
    pub doctor_id: Uuid,
    pub doctor_email: String,
}

impl TestHarness {
    pub async fn ensure_global_mandatory_consent(&self) -> Uuid {
        let existing: Option<Uuid> = sqlx::query_scalar(
            r#"
            SELECT id FROM consent_templates
            WHERE clinic_id IS NULL AND consent_type = 'Telemedicine'::consent_type
              AND is_active = TRUE AND is_mandatory = TRUE
            LIMIT 1
            "#,
        )
        .fetch_optional(&self.owner_pool)
        .await
        .expect("check global consent template");
        if let Some(id) = existing {
            return id;
        }
        sqlx::query_scalar(
            r#"
            INSERT INTO consent_templates (
                clinic_id, consent_type, version, title, title_ar,
                body_markdown, body_markdown_ar, document_hash, is_active, is_mandatory
            )
            VALUES (
                NULL, 'Telemedicine'::consent_type, 'v1.0-it',
                'Telemedicine Informed Consent', 'موافقة الطب الاتصالي',
                'I consent to telehealth clinical services.', 'أوافق على خدمات الطب الاتصالي.',
                encode(digest('v1.0-it-telemedicine', 'sha256'), 'hex'),
                TRUE, TRUE
            )
            RETURNING id
            "#,
        )
        .fetch_one(&self.owner_pool)
        .await
        .expect("insert global consent template")
    }

    pub async fn create_clinic_fixture(&self, tag: &str) -> ClinicFixture {
        let suffix = &Uuid::now_v7().simple().to_string()[..8];
        let pw_hash = self
            .state
            .passwords
            .hash_password(TEST_PASSWORD)
            .await
            .expect("hash test password");

        let clinic_id: Uuid = sqlx::query_scalar(
            r#"
            INSERT INTO clinics (name, name_ar, slug, default_currency, default_timezone)
            VALUES ($1, $2, $3, 'SAR', 'Asia/Riyadh')
            RETURNING id
            "#,
        )
        .bind(format!("Clinic {tag} {suffix}"))
        .bind(format!("عيادة {tag} {suffix}"))
        .bind(format!("clinic-{tag}-{suffix}"))
        .fetch_one(&self.owner_pool)
        .await
        .expect("insert clinic");

        let branch_id: Uuid = sqlx::query_scalar(
            r#"
            INSERT INTO branches (clinic_id, name, name_ar, code, branch_type, timezone)
            VALUES ($1, 'Riyadh Main', 'فرع الرياض الرئيسي', $2, 'Hybrid', 'Asia/Riyadh')
            RETURNING id
            "#,
        )
        .bind(clinic_id)
        .bind(format!("BR-{suffix}"))
        .fetch_one(&self.owner_pool)
        .await
        .expect("insert branch");

        let department_id: Uuid = sqlx::query_scalar(
            r#"
            INSERT INTO departments (clinic_id, branch_id, name, name_ar, specialty_code)
            VALUES ($1, $2, 'Internal Medicine', 'الباطنية', $3)
            RETURNING id
            "#,
        )
        .bind(clinic_id)
        .bind(branch_id)
        .bind(format!("INTMED-{suffix}"))
        .fetch_one(&self.owner_pool)
        .await
        .expect("insert department");

        let room_id: Uuid = sqlx::query_scalar(
            r#"
            INSERT INTO rooms (clinic_id, branch_id, department_id, room_number, name, name_ar)
            VALUES ($1, $2, $3, $4, 'Exam Room 1', 'غرفة الفحص 1')
            RETURNING id
            "#,
        )
        .bind(clinic_id)
        .bind(branch_id)
        .bind(department_id)
        .bind(format!("R-{suffix}"))
        .fetch_one(&self.owner_pool)
        .await
        .expect("insert room");

        let admin_email = format!("admin.{tag}.{suffix}@test.local");
        let admin_user_id = self
            .insert_active_staff(
                &admin_email,
                &pw_hash,
                "Admin",
                clinic_id,
                branch_id,
                &format!("ADM-{suffix}"),
                "Clinic Admin",
            )
            .await;

        let receptionist_email = format!("recep.{tag}.{suffix}@test.local");
        let receptionist_user_id = self
            .insert_active_staff(
                &receptionist_email,
                &pw_hash,
                "Receptionist",
                clinic_id,
                branch_id,
                &format!("REC-{suffix}"),
                "Front Desk",
            )
            .await;

        let doctor_email = format!("dr.{tag}.{suffix}@test.local");
        let doctor_user_id: Uuid = sqlx::query_scalar(
            r#"
            INSERT INTO users (email, email_verified_at, password_hash, role, full_name, full_name_ar, account_status)
            VALUES ($1, now(), $2, 'Doctor'::user_role, 'Dr. Integration Test', 'د. اختبار تكاملي', 'Active'::account_status)
            RETURNING id
            "#,
        )
        .bind(&doctor_email)
        .bind(&pw_hash)
        .fetch_one(&self.owner_pool)
        .await
        .expect("insert doctor user");

        let license_exp = Utc::now().date_naive() + Duration::days(365);
        let doctor_id: Uuid = sqlx::query_scalar(
            r#"
            INSERT INTO doctors (
                user_id, primary_clinic_id, license_number, license_expires_at,
                verification_status, verified_at, is_accepting_patients
            )
            VALUES ($1, $2, $3, $4, 'Approved'::doctor_verification_status, now(), TRUE)
            RETURNING id
            "#,
        )
        .bind(doctor_user_id)
        .bind(clinic_id)
        .bind(format!("SCFHS-{suffix}"))
        .bind(license_exp)
        .fetch_one(&self.owner_pool)
        .await
        .expect("insert approved doctor");

        sqlx::query(
            "INSERT INTO clinic_doctors (clinic_id, branch_id, doctor_id, is_primary_branch) VALUES ($1, $2, $3, TRUE)",
        )
        .bind(clinic_id)
        .bind(branch_id)
        .bind(doctor_id)
        .execute(&self.owner_pool)
        .await
        .expect("assign clinic_doctors");

        sqlx::query(
            "INSERT INTO department_doctors (department_id, doctor_id, is_primary_specialty) VALUES ($1, $2, TRUE)",
        )
        .bind(department_id)
        .bind(doctor_id)
        .execute(&self.owner_pool)
        .await
        .expect("assign department_doctors");

        sqlx::query(
            r#"
            INSERT INTO service_pricings (
                clinic_id, branch_id, department_id, doctor_id,
                service_code, service_name, service_name_ar, visit_type, unit_price, currency
            )
            VALUES ($1, $2, $3, $4, 'CONS-VID', 'Video Consultation', 'استشارة مرئية', 'Video'::visit_type, 200.00, 'SAR')
            "#,
        )
        .bind(clinic_id)
        .bind(branch_id)
        .bind(department_id)
        .bind(doctor_id)
        .execute(&self.owner_pool)
        .await
        .expect("insert consultation pricing");

        ClinicFixture {
            clinic_id,
            branch_id,
            department_id,
            room_id,
            admin_user_id,
            admin_email,
            receptionist_user_id,
            receptionist_email,
            doctor_user_id,
            doctor_id,
            doctor_email,
        }
    }

    #[allow(clippy::too_many_arguments)]
    async fn insert_active_staff(
        &self,
        email: &str,
        pw_hash: &str,
        role: &str,
        clinic_id: Uuid,
        branch_id: Uuid,
        employee_code: &str,
        full_name: &str,
    ) -> Uuid {
        let user_id: Uuid = sqlx::query_scalar(
            r#"
            INSERT INTO users (email, email_verified_at, password_hash, role, full_name, account_status)
            VALUES ($1, now(), $2, $3::user_role, $4, 'Active'::account_status)
            RETURNING id
            "#,
        )
        .bind(email)
        .bind(pw_hash)
        .bind(role)
        .bind(full_name)
        .fetch_one(&self.owner_pool)
        .await
        .expect("insert staff user");

        sqlx::query(
            r#"
            INSERT INTO staff_members (user_id, clinic_id, branch_id, staff_role, employee_code, is_active)
            VALUES ($1, $2, $3, $4::staff_role, $5, TRUE)
            "#,
        )
        .bind(user_id)
        .bind(clinic_id)
        .bind(branch_id)
        .bind(role)
        .bind(employee_code)
        .execute(&self.owner_pool)
        .await
        .expect("insert staff_members");

        user_id
    }

    pub async fn seed_daily_template(&self, fix: &ClinicFixture, target_date: NaiveDate) {
        let dow = target_date.weekday().num_days_from_sunday() as i16;
        sqlx::query(
            r#"
            INSERT INTO schedule_templates (
                clinic_id, branch_id, doctor_id, day_of_week,
                start_time_local, end_time_local, slot_duration_minutes, buffer_minutes,
                allowed_visit_types, effective_from
            )
            VALUES (
                $1, $2, $3, $4, $5, $6, 20, 5,
                ARRAY['Video'::visit_type, 'InPerson'::visit_type], CURRENT_DATE - 1
            )
            "#,
        )
        .bind(fix.clinic_id)
        .bind(fix.branch_id)
        .bind(fix.doctor_id)
        .bind(dow)
        .bind(NaiveTime::from_hms_opt(9, 0, 0).expect("09:00"))
        .bind(NaiveTime::from_hms_opt(12, 0, 0).expect("12:00"))
        .execute(&self.owner_pool)
        .await
        .expect("insert schedule template");
    }
}
