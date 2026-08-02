/* One data step writing three datasets, each with its own options, plus
   conditional output. All three are outputs; the options must be stripped
   from the names without losing the references. */

data adam.adae_ser (drop=_tmpflag)
     adam.adae_nonser (keep=usubjid aedecod aesev astdt)
     work.adae_excluded (where=(trtemfl ne "Y"));

   set adam.adae;

   length _tmpflag $ 1;
   _tmpflag = aeser;

   if trtemfl ne "Y" then output work.adae_excluded;
   else if aeser = "Y" then output adam.adae_ser;
   else output adam.adae_nonser;
run;
