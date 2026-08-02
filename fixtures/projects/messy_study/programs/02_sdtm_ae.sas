%include "macros/mstd_setup.sas";
%include "macros/m_check_dup.sas";

data work.ae_pre;
   set raw.aelog;
   length studyid $ 20 domain $ 2 usubjid $ 20;
   studyid = "&studyid";
   domain  = "AE";
   usubjid = catx("-", studyid, siteid, put(subject_number, z4.));
run;

proc sql;
   create table work.ae_coded as
      select a.*,
             d.aedecod,
             d.aebodsys
        from work.ae_pre as a
        left join dict.meddra_map as d
          on upcase(strip(a.event_text)) = upcase(strip(d.verbatim));
quit;

data sdtm.ae;
   set work.ae_coded;
   length aeterm $ 200 aesev $ 10 aeser $ 1;
   aeterm = strip(event_text);
   aesev  = upcase(severity);
   aeser  = ifc(serious_flag = "Y", "Y", "N");
   aestdtc = put(onset_date, yymmdd10.);
   aeendtc = put(resolution_date, yymmdd10.);
   keep studyid domain usubjid aeterm aedecod aebodsys aesev aeser aestdtc aeendtc;
run;

proc sort data=sdtm.ae;
   by usubjid aestdtc;
run;

proc sort data=sdtm.ae;
   by usubjid aestdtc;
run;

%check_dup(ds=sdtm.ae, by=usubjid aestdtc aedecod);
