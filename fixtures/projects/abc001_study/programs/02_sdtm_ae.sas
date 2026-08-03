/*---------------------------------------------------------------------------
  02_sdtm_ae.sas — SDTM AE with MedDRA coding applied.

  Produces : sdtm.ae
  Reads    : raw.ae, sdtm.dm, dict.meddra_pt
  Spec     : SDTM-IG 3.4, study spec section 3.4

  STATUS: not executed in SAS. Hand-written; reading-validated only.
  ---------------------------------------------------------------------------*/

%include "config/study_setup.sas";
%include "macros/m_core.sas";
%include "macros/m_lookup.sas";

%assert_exists(ds=raw.ae);

proc sort data=raw.ae out=work.ae_raw;
   by subjid aestdtc aeterm;
run;

/* Coding is a join against the dictionary, not a derivation. */
%apply_meddra(data=work.ae_raw, out=work.ae_coded);

data work.ae_pre;
   set work.ae_coded;
   length STUDYID $20 DOMAIN $2 USUBJID $40 AETERM $200
          AESEV $10 AESER $1 AEREL $20 AEOUT $40 AEACN $40;

   STUDYID = "&studyid";
   DOMAIN  = "AE";
   USUBJID = catx("-", "&studyid", put(siteid, z3.), put(subjid, z4.));

   AETERM  = strip(aeterm);
   AESTDTC = aestdtc;
   AEENDTC = aeendtc;

   AESEV = upcase(aesev);
   select (AESEV);
      when ("MILD")     AESEVN = 1;
      when ("MODERATE") AESEVN = 2;
      when ("SEVERE")   AESEVN = 3;
      otherwise         AESEVN = .;
   end;

   AEREL = upcase(aerel);
   AEOUT = upcase(aeout);
   AEACN = upcase(aeacn);

   AESDTH  = upcase(aesdth);
   AESLIFE = upcase(aeslife);
   AESHOSP = upcase(aeshosp);
   AESDISAB= upcase(aesdisab);
   AESCONG = upcase(aescong);
   AESMIE  = upcase(aesmie);

   %derive_aeser(out=AESER);
run;

/* AESEQ must be unique within subject and stable across reruns, so it is
   assigned after a deterministic sort. */
proc sort data=work.ae_pre;
   by USUBJID AESTDTC AEDECOD AETERM;
run;

data sdtm.ae;
   set work.ae_pre;
   by USUBJID;
   retain AESEQ 0;
   if first.USUBJID then AESEQ = 0;
   AESEQ + 1;

   keep STUDYID DOMAIN USUBJID AESEQ AETERM AEDECOD AEBODSYS AEBDSYCD
        AESTDTC AEENDTC AESEV AESEVN AESER AEREL AEOUT AEACN
        AESDTH AESLIFE AESHOSP AESDISAB AESCONG AESMIE;
run;
