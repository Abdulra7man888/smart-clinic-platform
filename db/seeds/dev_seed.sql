-- =============================================================================
-- Smart Clinic & Telemedicine Platform — Idempotent Development & Demo Seed
-- WARNING: STRICTLY FOR LOCAL DEVELOPMENT / DEMO / CI ENVIRONMENTS ONLY.
--          NEVER EXECUTE AGAINST PRODUCTION DATABASES.
--
-- Demo credentials for all seeded accounts:
--   Password: ClinicDemo!2026
--   Accounts:
--     PlatformAdmin     : platform.admin@alshifa.local
--     Clinic A Admin    : admin@alshifa.local
--     Clinic A Doctor 1 : dr.khalid@alshifa.local     (Approved — Cardiology)
--     Clinic A Doctor 2 : dr.noura@alshifa.local      (Approved — Dermatology)
--     Clinic A Doctor 4 : dr.pending@alshifa.local    (Pending verification queue)
--     Clinic A Nurse    : nurse@alshifa.local
--     Clinic A Reception: reception@alshifa.local
--     Clinic A Billing  : billing@alshifa.local
--     Patient (Primary) : patient@alshifa.local       (+ dependent child profile)
--     Clinic B Admin    : admin@alnoor.local          (Cross-clinic isolation)
--     Clinic B Doctor 3 : dr.omar@alnoor.local        (Approved — Family Medicine)
-- =============================================================================

BEGIN;

-- -----------------------------------------------------------------------------
-- 1. Clinics (2 Multi-Tenant Organizations)
-- -----------------------------------------------------------------------------
INSERT INTO clinics (
    id, name, name_ar, slug, primary_color,
    tax_registration_number, commercial_registration_number,
    default_currency, default_timezone, default_locale,
    cancellation_free_window_hours, no_show_grace_minutes, late_cancel_fee_percent,
    status
) VALUES
(
    '01900000-0000-7000-8000-000000000101',
    'Al-Shifa Medical Group',
    'مجموعة الشفاء الطبية',
    'al-shifa-medical',
    '#007A78',
    '310123456700003',
    '1010554321',
    'SAR', 'Asia/Riyadh', 'en',
    24, 15, 25.00,
    'Active'
),
(
    '01900000-0000-7000-8000-000000000102',
    'Al-Noor Specialist Clinic',
    'عيادات النور التخصصية',
    'al-noor-specialist',
    '#0F5B78',
    '310987654300003',
    '4030887654',
    'SAR', 'Asia/Riyadh', 'ar',
    12, 15, 20.00,
    'Active'
)
ON CONFLICT (id) DO NOTHING;

-- -----------------------------------------------------------------------------
-- 2. Branches (3 Branches across Riyadh & Jeddah)
-- -----------------------------------------------------------------------------
INSERT INTO branches (
    id, clinic_id, name, name_ar, code, branch_type,
    address_line1, city, country_code, postal_code, timezone, phone, email
) VALUES
(
    '01900000-0000-7000-8000-000000000201',
    '01900000-0000-7000-8000-000000000101',
    'Riyadh Olaya Main Hospital',
    'مستشفى الشفاء الرئيسي — العليا الرياض',
    'RYD-MAIN', 'Hybrid',
    'King Fahd Road, Al Olaya', 'Riyadh', 'SA', '12214',
    'Asia/Riyadh', '+966112000101', 'riyadh.main@alshifa.local'
),
(
    '01900000-0000-7000-8000-000000000202',
    '01900000-0000-7000-8000-000000000101',
    'Al-Shifa Virtual Telehealth Hub',
    'مركز الشفاء للطب الاتصالي الافتراضي',
    'RYD-VIRT', 'Virtual',
    'Digital Telehealth Operations', 'Riyadh', 'SA', '12214',
    'Asia/Riyadh', '+966112000102', 'telehealth@alshifa.local'
),
(
    '01900000-0000-7000-8000-000000000203',
    '01900000-0000-7000-8000-000000000102',
    'Jeddah Corniche Clinic',
    'فرع كورنيش جدة',
    'JED-CORN', 'Hybrid',
    'Al Shati District, Corniche Rd', 'Jeddah', 'SA', '23413',
    'Asia/Riyadh', '+966126000203', 'jeddah@alnoor.local'
)
ON CONFLICT (id) DO NOTHING;

-- -----------------------------------------------------------------------------
-- 3. Departments (4 Specialties)
-- -----------------------------------------------------------------------------
INSERT INTO departments (
    id, clinic_id, branch_id, name, name_ar, specialty_code, description, description_ar
) VALUES
(
    '01900000-0000-7000-8000-000000000301',
    '01900000-0000-7000-8000-000000000101',
    '01900000-0000-7000-8000-000000000201',
    'Cardiology', 'أمراض القلب والأوعية الدموية', 'CARDIO',
    'Non-invasive cardiology, hypertension, and preventive heart care.',
    'رعاية القلب غير الجراحية وعلاج ارتفاع ضغط الدم والوقاية القلبية.'
),
(
    '01900000-0000-7000-8000-000000000302',
    '01900000-0000-7000-8000-000000000101',
    '01900000-0000-7000-8000-000000000201',
    'Dermatology', 'الأمراض الجلدية', 'DERM',
    'Clinical dermatology, teledermatology, and skin allergy consultations.',
    'الأمراض الجلدية السريرية والطب الجلدي عن بُعد وحساسية الجلد.'
),
(
    '01900000-0000-7000-8000-000000000303',
    '01900000-0000-7000-8000-000000000101',
    '01900000-0000-7000-8000-000000000201',
    'Pediatrics', 'طب الأطفال', 'PEDS',
    'Well-child checks, pediatric triage, and acute family care.',
    'متابعة نمو الأطفال والفرز السريري والرعاية الأسرية العاجلة.'
),
(
    '01900000-0000-7000-8000-000000000304',
    '01900000-0000-7000-8000-000000000102',
    '01900000-0000-7000-8000-000000000203',
    'Family Medicine', 'طب الأسرة', 'FAMMED',
    'Primary care, chronic disease follow-up, and telehealth triage.',
    'الرعاية الأولية ومتابعة الأمراض المزمنة والطب الاتصالي.'
)
ON CONFLICT (id) DO NOTHING;

-- -----------------------------------------------------------------------------
-- 4. Physical Rooms (6 Consultation & Procedure Rooms)
-- -----------------------------------------------------------------------------
INSERT INTO rooms (
    id, clinic_id, branch_id, department_id, room_number, name, name_ar,
    floor, room_type, equipment_tags, operational_status
) VALUES
(
    '01900000-0000-7000-8000-000000000401',
    '01900000-0000-7000-8000-000000000101',
    '01900000-0000-7000-8000-000000000201',
    '01900000-0000-7000-8000-000000000301',
    'C-101', 'Cardiology Suite 1', 'عيادة القلب 1',
    'Floor 1', 'Consultation', ARRAY['ECG', 'BPMonitor', 'PulseOx'], 'Available'
),
(
    '01900000-0000-7000-8000-000000000402',
    '01900000-0000-7000-8000-000000000101',
    '01900000-0000-7000-8000-000000000201',
    '01900000-0000-7000-8000-000000000301',
    'C-102', 'Cardiology Echo Room', 'غرفة تخطيط القلب',
    'Floor 1', 'Procedure', ARRAY['Echo', 'ECG'], 'Available'
),
(
    '01900000-0000-7000-8000-000000000403',
    '01900000-0000-7000-8000-000000000101',
    '01900000-0000-7000-8000-000000000201',
    '01900000-0000-7000-8000-000000000302',
    'D-201', 'Dermatology Exam 1', 'عيادة الجلدية 1',
    'Floor 2', 'Consultation', ARRAY['Dermatoscope'], 'Available'
),
(
    '01900000-0000-7000-8000-000000000404',
    '01900000-0000-7000-8000-000000000101',
    '01900000-0000-7000-8000-000000000201',
    '01900000-0000-7000-8000-000000000303',
    'P-202', 'Pediatrics Suite 1', 'عيادة الأطفال 1',
    'Floor 2', 'Consultation', ARRAY['PediatricScale', 'Otoscope'], 'Available'
),
(
    '01900000-0000-7000-8000-000000000405',
    '01900000-0000-7000-8000-000000000101',
    '01900000-0000-7000-8000-000000000201',
    NULL,
    'T-100', 'Nurse Triage Bay', 'غرفة الفرز والقياسات الحيوية',
    'Floor 1', 'Triage', ARRAY['VitalsTower', 'Scale'], 'Available'
),
(
    '01900000-0000-7000-8000-000000000406',
    '01900000-0000-7000-8000-000000000102',
    '01900000-0000-7000-8000-000000000203',
    '01900000-0000-7000-8000-000000000304',
    'J-101', 'Family Consult 1', 'عيادة طب الأسرة 1',
    'Ground', 'Consultation', ARRAY['BPMonitor', 'Otoscope'], 'Available'
)
ON CONFLICT (id) DO NOTHING;

-- -----------------------------------------------------------------------------
-- 5. Demo Users Across All 6 Canonical Roles + Multi-Tenant Isolation Accounts
--    Verified Argon2id (m=65536,t=3,p=4) hash for: ClinicDemo!2026
-- -----------------------------------------------------------------------------
INSERT INTO users (
    id, email, email_verified_at, phone, phone_verified_at, password_hash,
    role, full_name, full_name_ar, preferred_locale, preferred_timezone, account_status
) VALUES
-- Platform Admin (Admin role with zero staff_members rows -> is_platform_admin = true)
(
    '01900000-0000-7000-8000-000000000500',
    'platform.admin@alshifa.local', now(), '+966500000500', now(),
    '$argon2id$v=19$m=65536,t=3,p=4$U21hcnRDbGluaWNEZXYyNg$VnWHPG0oc+4uwKWHSvLlqxHkPOhj8pz8jC5hNDig3HQ',
    'Admin', 'Faisal Al-Harbi (Platform Admin)', 'فيصل الحربي (مدير المنصة)', 'en', 'Asia/Riyadh', 'Active'
),
-- Clinic A Admin
(
    '01900000-0000-7000-8000-000000000501',
    'admin@alshifa.local', now(), '+966500000501', now(),
    '$argon2id$v=19$m=65536,t=3,p=4$U21hcnRDbGluaWNEZXYyNg$VnWHPG0oc+4uwKWHSvLlqxHkPOhj8pz8jC5hNDig3HQ',
    'Admin', 'Layla Al-Qahtani', 'ليلى القحطاني', 'en', 'Asia/Riyadh', 'Active'
),
-- Clinic A Doctor 1 (Approved — Cardiology)
(
    '01900000-0000-7000-8000-000000000502',
    'dr.khalid@alshifa.local', now(), '+966500000502', now(),
    '$argon2id$v=19$m=65536,t=3,p=4$U21hcnRDbGluaWNEZXYyNg$VnWHPG0oc+4uwKWHSvLlqxHkPOhj8pz8jC5hNDig3HQ',
    'Doctor', 'Dr. Khalid Al-Mansoor', 'د. خالد المنصور', 'en', 'Asia/Riyadh', 'Active'
),
-- Clinic A Doctor 2 (Approved — Dermatology)
(
    '01900000-0000-7000-8000-000000000503',
    'dr.noura@alshifa.local', now(), '+966500000503', now(),
    '$argon2id$v=19$m=65536,t=3,p=4$U21hcnRDbGluaWNEZXYyNg$VnWHPG0oc+4uwKWHSvLlqxHkPOhj8pz8jC5hNDig3HQ',
    'Doctor', 'Dr. Noura Al-Saud', 'د. نورة آل سعود', 'ar', 'Asia/Riyadh', 'Active'
),
-- Clinic A Nurse
(
    '01900000-0000-7000-8000-000000000504',
    'nurse@alshifa.local', now(), '+966500000504', now(),
    '$argon2id$v=19$m=65536,t=3,p=4$U21hcnRDbGluaWNEZXYyNg$VnWHPG0oc+4uwKWHSvLlqxHkPOhj8pz8jC5hNDig3HQ',
    'Nurse', 'Maha Al-Otaibi', 'مها العتيبي', 'en', 'Asia/Riyadh', 'Active'
),
-- Clinic A Receptionist
(
    '01900000-0000-7000-8000-000000000505',
    'reception@alshifa.local', now(), '+966500000505', now(),
    '$argon2id$v=19$m=65536,t=3,p=4$U21hcnRDbGluaWNEZXYyNg$VnWHPG0oc+4uwKWHSvLlqxHkPOhj8pz8jC5hNDig3HQ',
    'Receptionist', 'Saud Al-Dosari', 'سعود الدوسري', 'en', 'Asia/Riyadh', 'Active'
),
-- Clinic A Billing Specialist
(
    '01900000-0000-7000-8000-000000000506',
    'billing@alshifa.local', now(), '+966500000506', now(),
    '$argon2id$v=19$m=65536,t=3,p=4$U21hcnRDbGluaWNEZXYyNg$VnWHPG0oc+4uwKWHSvLlqxHkPOhj8pz8jC5hNDig3HQ',
    'BillingSpecialist', 'Huda Al-Ghamdi', 'هدى الغامدي', 'en', 'Asia/Riyadh', 'Active'
),
-- Demo Patient (Primary Guardian)
(
    '01900000-0000-7000-8000-000000000507',
    'patient@alshifa.local', now(), '+966500000507', now(),
    '$argon2id$v=19$m=65536,t=3,p=4$U21hcnRDbGluaWNEZXYyNg$VnWHPG0oc+4uwKWHSvLlqxHkPOhj8pz8jC5hNDig3HQ',
    'Patient', 'Salman Al-Zahrani', 'سلمان الزهراني', 'en', 'Asia/Riyadh', 'Active'
),
-- Clinic A Pending Doctor (for SCR-057 Verification Queue demo)
(
    '01900000-0000-7000-8000-000000000508',
    'dr.pending@alshifa.local', now(), '+966500000508', now(),
    '$argon2id$v=19$m=65536,t=3,p=4$U21hcnRDbGluaWNEZXYyNg$VnWHPG0oc+4uwKWHSvLlqxHkPOhj8pz8jC5hNDig3HQ',
    'Doctor', 'Dr. Reem Al-Shammari', 'د. ريم الشمري', 'ar', 'Asia/Riyadh', 'Active'
),
-- Clinic B Admin (Cross-clinic isolation demo)
(
    '01900000-0000-7000-8000-000000000509',
    'admin@alnoor.local', now(), '+966500000509', now(),
    '$argon2id$v=19$m=65536,t=3,p=4$U21hcnRDbGluaWNEZXYyNg$VnWHPG0oc+4uwKWHSvLlqxHkPOhj8pz8jC5hNDig3HQ',
    'Admin', 'Yasser Al-Juhani', 'ياسر الجهني', 'ar', 'Asia/Riyadh', 'Active'
),
-- Clinic B Doctor 3 (Approved — Family Medicine)
(
    '01900000-0000-7000-8000-000000000510',
    'dr.omar@alnoor.local', now(), '+966500000510', now(),
    '$argon2id$v=19$m=65536,t=3,p=4$U21hcnRDbGluaWNEZXYyNg$VnWHPG0oc+4uwKWHSvLlqxHkPOhj8pz8jC5hNDig3HQ',
    'Doctor', 'Dr. Omar Al-Sulaiman', 'د. عمر السليمان', 'en', 'Asia/Riyadh', 'Active'
)
ON CONFLICT (id) DO NOTHING;

-- -----------------------------------------------------------------------------
-- 6. Staff Memberships (Admin, Nurse, Receptionist, BillingSpecialist)
-- -----------------------------------------------------------------------------
INSERT INTO staff_members (
    id, user_id, clinic_id, branch_id, staff_role, employee_code, job_title,
    nursing_license_number, is_active, hired_at
) VALUES
(
    '01900000-0000-7000-8000-000000000601',
    '01900000-0000-7000-8000-000000000501',
    '01900000-0000-7000-8000-000000000101',
    '01900000-0000-7000-8000-000000000201',
    'Admin', 'SHF-ADM-001', 'Clinic Operations Director', NULL, TRUE, '2024-01-15'
),
(
    '01900000-0000-7000-8000-000000000602',
    '01900000-0000-7000-8000-000000000504',
    '01900000-0000-7000-8000-000000000101',
    '01900000-0000-7000-8000-000000000201',
    'Nurse', 'SHF-NRS-001', 'Lead Triage Nurse', 'SCFHS-RN-90112', TRUE, '2024-02-01'
),
(
    '01900000-0000-7000-8000-000000000603',
    '01900000-0000-7000-8000-000000000505',
    '01900000-0000-7000-8000-000000000101',
    '01900000-0000-7000-8000-000000000201',
    'Receptionist', 'SHF-REC-001', 'Senior Front-Desk Coordinator', NULL, TRUE, '2024-03-01'
),
(
    '01900000-0000-7000-8000-000000000604',
    '01900000-0000-7000-8000-000000000506',
    '01900000-0000-7000-8000-000000000101',
    '01900000-0000-7000-8000-000000000201',
    'BillingSpecialist', 'SHF-BIL-001', 'Revenue Cycle & ZATCA Specialist', NULL, TRUE, '2024-03-10'
),
(
    '01900000-0000-7000-8000-000000000605',
    '01900000-0000-7000-8000-000000000509',
    '01900000-0000-7000-8000-000000000102',
    '01900000-0000-7000-8000-000000000203',
    'Admin', 'NOR-ADM-001', 'Clinic Administrator', NULL, TRUE, '2024-01-20'
)
ON CONFLICT (id) DO NOTHING;

-- -----------------------------------------------------------------------------
-- 7. Doctors (3 Verified + 1 Pending Verification) & Branch/Department Links
-- -----------------------------------------------------------------------------
INSERT INTO doctors (
    id, user_id, primary_clinic_id, license_number, license_issuing_authority,
    license_expires_at, verification_status, verified_by_user_id, verified_at,
    bio, bio_ar, years_of_experience, languages,
    compensation_model, commission_rate_percent, is_accepting_patients, is_available_now,
    average_rating, review_count
) VALUES
(
    '01900000-0000-7000-8000-000000000701',
    '01900000-0000-7000-8000-000000000502',
    '01900000-0000-7000-8000-000000000101',
    'SCFHS-MD-100201', 'SCFHS', (CURRENT_DATE + INTERVAL '2 years')::DATE,
    'Approved', '01900000-0000-7000-8000-000000000501', now(),
    'Senior Consultant Cardiologist with 14 years of clinical experience in preventive cardiology and tele-monitoring.',
    'استشاري أول أمراض القلب بخبرة 14 عاماً في طب القلب الوقائي والمتابعة عن بُعد.',
    14, ARRAY['en', 'ar'], 'Salaried', NULL, TRUE, TRUE, 4.90, 42
),
(
    '01900000-0000-7000-8000-000000000702',
    '01900000-0000-7000-8000-000000000503',
    '01900000-0000-7000-8000-000000000101',
    'SCFHS-MD-100202', 'SCFHS', (CURRENT_DATE + INTERVAL '18 months')::DATE,
    'Approved', '01900000-0000-7000-8000-000000000501', now(),
    'Board-certified Dermatologist specializing in teledermatology, eczema, and pediatric skin conditions.',
    'استشارية الأمراض الجلدية المتخصصة في الطب الجلدي الاتصالي والأكزيما وحساسية الجلد.',
    9, ARRAY['ar', 'en'], 'Hybrid', 20.00, TRUE, TRUE, 4.85, 28
),
(
    '01900000-0000-7000-8000-000000000703',
    '01900000-0000-7000-8000-000000000510',
    '01900000-0000-7000-8000-000000000102',
    'SCFHS-MD-200301', 'SCFHS', (CURRENT_DATE + INTERVAL '2 years')::DATE,
    'Approved', '01900000-0000-7000-8000-000000000509', now(),
    'Family Medicine consultant providing comprehensive chronic-care and virtual consultations in Jeddah.',
    'استشاري طب الأسرة لتقديم الرعاية الشاملة للأمراض المزمنة والاستشارات المرئية في جدة.',
    11, ARRAY['en', 'ar'], 'Commission', 30.00, TRUE, FALSE, 4.75, 19
),
(
    '01900000-0000-7000-8000-000000000704',
    '01900000-0000-7000-8000-000000000508',
    '01900000-0000-7000-8000-000000000101',
    'SCFHS-MD-100204', 'SCFHS', (CURRENT_DATE + INTERVAL '1 year')::DATE,
    'Pending', NULL, NULL,
    'Pediatrician awaiting initial Admin license verification in the onboarding queue.',
    'طبيبة أطفال بانتظار اعتماد الترخيص الطبي من إدارة العيادة.',
    6, ARRAY['ar', 'en'], 'Salaried', NULL, TRUE, FALSE, 0.00, 0
)
ON CONFLICT (id) DO NOTHING;

INSERT INTO clinic_doctors (id, clinic_id, branch_id, doctor_id, is_primary_branch, is_active) VALUES
('01900000-0000-7000-8000-000000000801', '01900000-0000-7000-8000-000000000101', '01900000-0000-7000-8000-000000000201', '01900000-0000-7000-8000-000000000701', TRUE, TRUE),
('01900000-0000-7000-8000-000000000802', '01900000-0000-7000-8000-000000000101', '01900000-0000-7000-8000-000000000202', '01900000-0000-7000-8000-000000000701', FALSE, TRUE),
('01900000-0000-7000-8000-000000000803', '01900000-0000-7000-8000-000000000101', '01900000-0000-7000-8000-000000000201', '01900000-0000-7000-8000-000000000702', TRUE, TRUE),
('01900000-0000-7000-8000-000000000804', '01900000-0000-7000-8000-000000000102', '01900000-0000-7000-8000-000000000203', '01900000-0000-7000-8000-000000000703', TRUE, TRUE),
('01900000-0000-7000-8000-000000000805', '01900000-0000-7000-8000-000000000101', '01900000-0000-7000-8000-000000000201', '01900000-0000-7000-8000-000000000704', TRUE, TRUE)
ON CONFLICT (id) DO NOTHING;

INSERT INTO department_doctors (department_id, doctor_id, is_primary_specialty) VALUES
('01900000-0000-7000-8000-000000000301', '01900000-0000-7000-8000-000000000701', TRUE),
('01900000-0000-7000-8000-000000000302', '01900000-0000-7000-8000-000000000702', TRUE),
('01900000-0000-7000-8000-000000000304', '01900000-0000-7000-8000-000000000703', TRUE),
('01900000-0000-7000-8000-000000000303', '01900000-0000-7000-8000-000000000704', TRUE)
ON CONFLICT (department_id, doctor_id) DO NOTHING;

-- -----------------------------------------------------------------------------
-- 8. Patients (Primary Patient + Dependent Child Profile)
-- -----------------------------------------------------------------------------
INSERT INTO patients (
    id, user_id, guardian_patient_id, guardian_relationship, mrn,
    first_name, last_name, full_name_ar, date_of_birth, biological_sex, blood_type,
    nationality_code, is_vat_exempt_citizen, contact_email, contact_phone,
    emergency_contact_name, emergency_contact_phone, emergency_contact_relation
) VALUES
(
    '01900000-0000-7000-8000-000000000901',
    '01900000-0000-7000-8000-000000000507',
    NULL, 'Self', 'MRN-SHF-100001',
    'Salman', 'Al-Zahrani', 'سلمان الزهراني', '1989-04-18', 'Male', 'O+',
    'SA', TRUE, 'patient@alshifa.local', '+966500000507',
    'Nadia Al-Zahrani', '+966500009999', 'Spouse'
),
(
    '01900000-0000-7000-8000-000000000902',
    NULL,
    '01900000-0000-7000-8000-000000000901', 'Child', 'MRN-SHF-100002',
    'Yara', 'Al-Zahrani', 'يارا الزهراني', '2019-11-05', 'Female', 'O+',
    'SA', TRUE, 'patient@alshifa.local', '+966500000507',
    'Salman Al-Zahrani', '+966500000507', 'Parent'
)
ON CONFLICT (id) DO NOTHING;

-- -----------------------------------------------------------------------------
-- 9. Mandatory Global Consent Templates & Signed Records for Demo Patient
-- -----------------------------------------------------------------------------
INSERT INTO consent_templates (
    id, clinic_id, consent_type, version, title, title_ar,
    body_markdown, body_markdown_ar, document_hash, is_active, is_mandatory
) VALUES
(
    '01900000-0000-7000-8000-000000001001',
    NULL, 'Telemedicine', 'v1.0',
    'Telemedicine & Virtual Care Informed Consent',
    'الموافقة المستنيرة على خدمات الطب الاتصالي والرعاية الافتراضية',
    'I understand the scope, clinical benefits, and technical limitations of virtual video/audio consultations and consent to receive care via Al-Shifa Smart Clinic.',
    'أقر بفهمي لنطاق وفوائد ومحددات الاستشارات المرئية والصوتية عن بُعد، وأوافق على تلقي الرعاية الطبية عبر منصة عيادات الشفاء الذكية.',
    encode(digest('alshifa-telemedicine-v1.0', 'sha256'), 'hex'),
    TRUE, TRUE
),
(
    '01900000-0000-7000-8000-000000001002',
    NULL, 'PrivacyPolicy', 'v1.0',
    'PDPL & Clinical Health Data Privacy Notice',
    'إشعار خصوصية البيانات الصحية ونظام حماية البيانات الشخصية',
    'I acknowledge how my protected health information (PHI) is encrypted, audited, and shared strictly with authorized care providers under PDPL/HIPAA standards.',
    'أقر بعلمي بكيفية تشفير وتدقيق بياناتي الصحية المحمية ومشاركتها حصراً مع مقدمي الرعاية المخولين وفق نظام حماية البيانات الشخصية.',
    encode(digest('alshifa-privacy-v1.0', 'sha256'), 'hex'),
    TRUE, TRUE
)
ON CONFLICT (id) DO NOTHING;

INSERT INTO consent_records (
    id, clinic_id, patient_id, signed_by_user_id, consent_template_id,
    consent_type, policy_version, accepted, document_hash
) VALUES
(
    '01900000-0000-7000-8000-000000001011',
    NULL, '01900000-0000-7000-8000-000000000901', '01900000-0000-7000-8000-000000000507',
    '01900000-0000-7000-8000-000000001001', 'Telemedicine', 'v1.0', TRUE,
    encode(digest('alshifa-telemedicine-v1.0', 'sha256'), 'hex')
),
(
    '01900000-0000-7000-8000-000000001012',
    NULL, '01900000-0000-7000-8000-000000000901', '01900000-0000-7000-8000-000000000507',
    '01900000-0000-7000-8000-000000001002', 'PrivacyPolicy', 'v1.0', TRUE,
    encode(digest('alshifa-privacy-v1.0', 'sha256'), 'hex')
)
ON CONFLICT (id) DO NOTHING;

-- -----------------------------------------------------------------------------
-- 10. Weekly Schedule Templates (Sun..Thu 09:00-17:00 Asia/Riyadh)
-- -----------------------------------------------------------------------------
INSERT INTO schedule_templates (
    id, clinic_id, branch_id, doctor_id, day_of_week,
    start_time_local, end_time_local, slot_duration_minutes, buffer_minutes,
    allowed_visit_types, effective_from
) VALUES
-- Dr. Khalid (Cardiology, Riyadh Main — Sun..Thu)
('01900000-0000-7000-8000-000000001100', '01900000-0000-7000-8000-000000000101', '01900000-0000-7000-8000-000000000201', '01900000-0000-7000-8000-000000000701', 0, '09:00', '17:00', 20, 5, ARRAY['Video'::visit_type, 'AudioOnly'::visit_type, 'InPerson'::visit_type], CURRENT_DATE - 30),
('01900000-0000-7000-8000-000000001101', '01900000-0000-7000-8000-000000000101', '01900000-0000-7000-8000-000000000201', '01900000-0000-7000-8000-000000000701', 1, '09:00', '17:00', 20, 5, ARRAY['Video'::visit_type, 'AudioOnly'::visit_type, 'InPerson'::visit_type], CURRENT_DATE - 30),
('01900000-0000-7000-8000-000000001102', '01900000-0000-7000-8000-000000000101', '01900000-0000-7000-8000-000000000201', '01900000-0000-7000-8000-000000000701', 2, '09:00', '17:00', 20, 5, ARRAY['Video'::visit_type, 'AudioOnly'::visit_type, 'InPerson'::visit_type], CURRENT_DATE - 30),
('01900000-0000-7000-8000-000000001103', '01900000-0000-7000-8000-000000000101', '01900000-0000-7000-8000-000000000201', '01900000-0000-7000-8000-000000000701', 3, '09:00', '17:00', 20, 5, ARRAY['Video'::visit_type, 'AudioOnly'::visit_type, 'InPerson'::visit_type], CURRENT_DATE - 30),
('01900000-0000-7000-8000-000000001104', '01900000-0000-7000-8000-000000000101', '01900000-0000-7000-8000-000000000201', '01900000-0000-7000-8000-000000000701', 4, '09:00', '15:00', 20, 5, ARRAY['Video'::visit_type, 'AudioOnly'::visit_type, 'InPerson'::visit_type], CURRENT_DATE - 30),
-- Dr. Noura (Dermatology, Riyadh Main — Sun..Thu)
('01900000-0000-7000-8000-000000001110', '01900000-0000-7000-8000-000000000101', '01900000-0000-7000-8000-000000000201', '01900000-0000-7000-8000-000000000702', 0, '10:00', '18:00', 25, 5, ARRAY['Video'::visit_type, 'InPerson'::visit_type], CURRENT_DATE - 30),
('01900000-0000-7000-8000-000000001111', '01900000-0000-7000-8000-000000000101', '01900000-0000-7000-8000-000000000201', '01900000-0000-7000-8000-000000000702', 1, '10:00', '18:00', 25, 5, ARRAY['Video'::visit_type, 'InPerson'::visit_type], CURRENT_DATE - 30),
('01900000-0000-7000-8000-000000001112', '01900000-0000-7000-8000-000000000101', '01900000-0000-7000-8000-000000000201', '01900000-0000-7000-8000-000000000702', 2, '10:00', '18:00', 25, 5, ARRAY['Video'::visit_type, 'InPerson'::visit_type], CURRENT_DATE - 30),
('01900000-0000-7000-8000-000000001113', '01900000-0000-7000-8000-000000000101', '01900000-0000-7000-8000-000000000201', '01900000-0000-7000-8000-000000000702', 3, '10:00', '18:00', 25, 5, ARRAY['Video'::visit_type, 'InPerson'::visit_type], CURRENT_DATE - 30),
('01900000-0000-7000-8000-000000001114', '01900000-0000-7000-8000-000000000101', '01900000-0000-7000-8000-000000000201', '01900000-0000-7000-8000-000000000702', 4, '10:00', '16:00', 25, 5, ARRAY['Video'::visit_type, 'InPerson'::visit_type], CURRENT_DATE - 30),
-- Dr. Omar (Family Medicine, Jeddah Corniche — Sun..Wed)
('01900000-0000-7000-8000-000000001120', '01900000-0000-7000-8000-000000000102', '01900000-0000-7000-8000-000000000203', '01900000-0000-7000-8000-000000000703', 0, '09:00', '16:00', 20, 5, ARRAY['Video'::visit_type, 'AudioOnly'::visit_type, 'InPerson'::visit_type], CURRENT_DATE - 30),
('01900000-0000-7000-8000-000000001121', '01900000-0000-7000-8000-000000000102', '01900000-0000-7000-8000-000000000203', '01900000-0000-7000-8000-000000000703', 1, '09:00', '16:00', 20, 5, ARRAY['Video'::visit_type, 'AudioOnly'::visit_type, 'InPerson'::visit_type], CURRENT_DATE - 30),
('01900000-0000-7000-8000-000000001122', '01900000-0000-7000-8000-000000000102', '01900000-0000-7000-8000-000000000203', '01900000-0000-7000-8000-000000000703', 2, '09:00', '16:00', 20, 5, ARRAY['Video'::visit_type, 'AudioOnly'::visit_type, 'InPerson'::visit_type], CURRENT_DATE - 30),
('01900000-0000-7000-8000-000000001123', '01900000-0000-7000-8000-000000000102', '01900000-0000-7000-8000-000000000203', '01900000-0000-7000-8000-000000000703', 3, '09:00', '16:00', 20, 5, ARRAY['Video'::visit_type, 'AudioOnly'::visit_type, 'InPerson'::visit_type], CURRENT_DATE - 30)
ON CONFLICT (id) DO NOTHING;

-- -----------------------------------------------------------------------------
-- 11. Consultation Service Pricings & Promo Codes (ZATCA SAR)
-- -----------------------------------------------------------------------------
INSERT INTO service_pricings (
    id, clinic_id, branch_id, department_id, doctor_id,
    service_code, service_name, service_name_ar, visit_type,
    unit_price, currency, vat_category, default_vat_rate, effective_from
) VALUES
('01900000-0000-7000-8000-000000001201', '01900000-0000-7000-8000-000000000101', NULL, NULL, NULL, 'CPT-99213-VID', 'Standard Video Consultation', 'استشارة مرئية قياسية', 'Video', 200.00, 'SAR', 'Standard15', 15.00, CURRENT_DATE - 30),
('01900000-0000-7000-8000-000000001202', '01900000-0000-7000-8000-000000000101', NULL, NULL, NULL, 'CPT-99442-AUD', 'Audio-Only Consultation', 'استشارة صوتية', 'AudioOnly', 150.00, 'SAR', 'Standard15', 15.00, CURRENT_DATE - 30),
('01900000-0000-7000-8000-000000001203', '01900000-0000-7000-8000-000000000101', NULL, NULL, NULL, 'CPT-99214-INP', 'In-Clinic Consultation', 'استشارة حضورية في العيادة', 'InPerson', 250.00, 'SAR', 'Standard15', 15.00, CURRENT_DATE - 30),
('01900000-0000-7000-8000-000000001204', '01900000-0000-7000-8000-000000000101', '01900000-0000-7000-8000-000000000201', '01900000-0000-7000-8000-000000000301', '01900000-0000-7000-8000-000000000701', 'CARDIO-CONS', 'Senior Cardiology Video Consult', 'استشارة قلب مرئية — استشاري أول', 'Video', 300.00, 'SAR', 'Standard15', 15.00, CURRENT_DATE - 30),
('01900000-0000-7000-8000-000000001205', '01900000-0000-7000-8000-000000000102', NULL, NULL, NULL, 'FAM-VID', 'Family Medicine Video Consult', 'استشارة طب الأسرة المرئية', 'Video', 180.00, 'SAR', 'Standard15', 15.00, CURRENT_DATE - 30),
('01900000-0000-7000-8000-000000001206', '01900000-0000-7000-8000-000000000102', NULL, NULL, NULL, 'FAM-INP', 'Family Medicine In-Clinic Consult', 'استشارة طب الأسرة الحضورية', 'InPerson', 220.00, 'SAR', 'Standard15', 15.00, CURRENT_DATE - 30)
ON CONFLICT (id) DO NOTHING;

INSERT INTO promo_codes (
    id, clinic_id, code, description, discount_type, discount_value,
    max_uses, valid_from, valid_until, is_active
) VALUES
('01900000-0000-7000-8000-000000001301', '01900000-0000-7000-8000-000000000101', 'WELCOME20', '20% off first telehealth visit', 'Percentage', 20.00, 500, now() - INTERVAL '1 day', now() + INTERVAL '365 days', TRUE),
('01900000-0000-7000-8000-000000001302', '01900000-0000-7000-8000-000000000101', 'SHIFA50', '50 SAR flat consultation discount', 'FixedAmount', 50.00, 200, now() - INTERVAL '1 day', now() + INTERVAL '180 days', TRUE),
('01900000-0000-7000-8000-000000001303', '01900000-0000-7000-8000-000000000102', 'NOOR15', '15% Jeddah launch promo', 'Percentage', 15.00, 300, now() - INTERVAL '1 day', now() + INTERVAL '180 days', TRUE)
ON CONFLICT (id) DO NOTHING;

-- -----------------------------------------------------------------------------
-- 12. Dynamic Pre-Visit Triage Questionnaires (Platform Default + Cardiology)
-- -----------------------------------------------------------------------------
INSERT INTO triage_questionnaires (
    id, clinic_id, department_id, name, name_ar, version, questions_schema, is_active
) VALUES
(
    '01900000-0000-7000-8000-000000001401',
    NULL, NULL,
    'General Pre-Visit Symptom Intake',
    'استبيان الأعراض العام قبل الزيارة',
    1,
    '[
      {"id":"symptom_duration_days","label":"Symptom duration (days)","label_ar":"مدة الأعراض (بالأيام)","type":"number","required":true},
      {"id":"has_fever","label":"Fever or chills in the last 48 hours?","label_ar":"هل عانيت من حمى أو قشعريرة خلال آخر 48 ساعة؟","type":"boolean"},
      {"id":"current_medications","label":"Current medications taken today","label_ar":"الأدوية الحالية المتناولة اليوم","type":"text"}
    ]'::jsonb,
    TRUE
),
(
    '01900000-0000-7000-8000-000000001402',
    '01900000-0000-7000-8000-000000000101',
    '01900000-0000-7000-8000-000000000301',
    'Cardiology Pre-Visit Risk Intake',
    'استبيان تقييم أمراض القلب قبل الزيارة',
    1,
    '[
      {"id":"chest_discomfort","label":"Chest pain, pressure, or tightness?","label_ar":"ألم أو ضغط أو ضيق في الصدر؟","type":"boolean"},
      {"id":"shortness_of_breath","label":"Shortness of breath at rest or exertion?","label_ar":"ضيق في التنفس عند الراحة أو المجهود؟","type":"boolean"},
      {"id":"palpitations_pattern","label":"Palpitations frequency","label_ar":"تكرار خفقان القلب","type":"select","options":["None","Occasional","Daily","Continuous"]}
    ]'::jsonb,
    TRUE
)
ON CONFLICT (id) DO NOTHING;

COMMIT;
