/* Dataset options in every position they occur. All must be stripped from the
   name; none of the option values are dataset references. */

data work.opts_out (label="Filtered vitals" compress=yes);
   set sdtm.vs (keep=usubjid vstestcd vsstresn vsdtc
                where=(vstestcd = "SYSBP" and vsstresn > .)
                rename=(vsstresn=aval vsdtc=adtc));
run;

proc sort data=sdtm.lb (where=(lbcat = "CHEMISTRY"))
          out=work.lb_chem (drop=lbnam index=(usubjid));
   by usubjid lbtestcd;
run;

data work.spaced;
   set sdtm.ae ( where = ( aesev = "SEVERE" ) obs = 100 );
run;

data work.nested_parens;
   set work.opts_out (where=(aval > 140 and (adtc ne " " or usubjid = "ABC-001-0001")));
run;
