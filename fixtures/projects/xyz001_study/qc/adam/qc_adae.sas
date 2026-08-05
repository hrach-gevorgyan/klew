/*----------------------------------------------------------------------------
  Study    : XYZ001
  Program  : qc_adae.sas
  Purpose  : Independent rebuild of ADAE for QC.
  Inputs   : SDTM.AE, ADAM.ADSL
  Output   : QC.ADAE
  Author   : Statistical Programming (QC)
  Created  : 2023-08-16
  ----------------------------------------------------------------------------
  Written from the ADaM specification in SQL, deliberately not in the shape of
  the production DATA step, so that a shared misreading of the spec shows up
  as a difference rather than being reproduced twice.
  ----------------------------------------------------------------------------*/

%assert_exists(data=sdtm.ae, minobs=1);

proc sql;
   create table qc.adae as
   select a.USUBJID,
          a.AESEQ, a.AEDECOD, a.AEBODSYS, a.AESEV, a.AESER,
          b.TRT01A as TRTA length = 20,
          b.TRT01AN as TRTAN,
          input(a.AESTDTC, ?? is8601da.) as ASTDT format = is8601da.,
          case when input(a.AESTDTC, ?? is8601da.) >= b.TRTSDT
                and (b.TRTEDT is null
                     or input(a.AESTDTC, ?? is8601da.) <= b.TRTEDT + 30)
               then "Y" else "" end as TRTEMFL length = 1
   from sdtm.ae as a
   inner join adam.adsl as b
     on a.USUBJID = b.USUBJID
   order by a.USUBJID, a.AESEQ;
quit;

%qc_compare(base=adam.adae, comp=qc.adae, out=qc_adae);
